use crate::assets::IconCache;
use crate::slates::{
    allowed_talents_for_slot, evaluate_slate_board, find_talent, is_playable_cell,
    slate_texture_url, CopyDirection, GodKind, PlacedSlate, SlateBoard, SlateBoardEval, SlateKind,
    TalentTier, BOARD_SIZE,
};
use crate::ui_widgets::{
    scaled_font, scaled_size, ARCANE_CYAN, BG_INNER_CARD, BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD,
    EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY, RARITY_PRECIOUS, RARITY_RARE, RED_DOWN, STEEL_BORDER,
    STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

// 預設彈窗固定 PX 尺寸（滿版頁面則以實際可用寬高精準計算，保證填滿且絕不超出）
pub const SLATE_MODAL_FIXED_W: f32 = 1120.0;
pub const SLATE_MODAL_FIXED_H: f32 = 680.0;
pub const SLATE_COL_GAP: f32 = 10.0;

/// 神格石板編輯器的互動 UI 狀態（不需持久化）
#[derive(Debug, Default)]
pub struct SlateEditorUiState {
    pub selected_uid: Option<u64>,
    pub dragging_uid: Option<u64>,
    pub drag_grab_offset: (i32, i32),
    pub drag_hover_origin: Option<(i32, i32)>,
    pub show_tips_popover: bool,
    pub confirm_clear_all: bool,
    /// 每個天賦槽各自獨立的內建即時搜尋字串（最多 8 槽）
    pub slot_searches: [String; 8],
    /// 目前開啟置中詞條挑選視窗的 (石板 uid, 槽位索引)
    pub picking_slot: Option<(u64, usize)>,
    /// 挑選視窗的稀有度／詞條階級快篩（藍魔法/紫稀有/橙傳奇/核心/冥王烙印）
    pub picker_tier_filter: Option<TalentTier>,
    /// 挑選視窗的天賦板快篩（如 秘術師 / 元素師 / 知識之神；空字串代表全部）
    pub picker_board_filter: String,
    /// 挑選視窗的額外分類快篩（神之譜系 / 冥王石板專用）
    pub picker_cat_filter: String,
    pub toast_message: Option<String>,
}

impl SlateEditorUiState {
    pub fn clear_slot_searches(&mut self) {
        for s in &mut self.slot_searches {
            s.clear();
        }
        self.picking_slot = None;
        self.picker_tier_filter = None;
        self.picker_board_filter.clear();
        self.picker_cat_filter.clear();
    }
}

/// 從石板詞條前綴擷取天賦板名稱（例如 `[秘術師] +4% 最大魔力` → `秘術師`、`【勇者·入靜】...` → `勇者`）
fn extract_talent_board_tag(text: &str) -> Option<&str> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let tag = rest[..end].trim();
            if !tag.is_empty() {
                return Some(tag);
            }
        }
    }
    if let Some(rest) = t.strip_prefix('【') {
        if let Some(end) = rest.find('】') {
            let inner = rest[..end].trim();
            if let Some(dot) = inner.find('·') {
                let tag = inner[..dot].trim();
                if !tag.is_empty() {
                    return Some(tag);
                }
            }
        }
    }
    None
}

fn tier_filter_label(tier: TalentTier) -> &'static str {
    match tier {
        TalentTier::Minor => "魔法 (藍·小型)",
        TalentTier::Medium => "稀有 (紫·中型)",
        TalentTier::LegendaryMedium => "傳奇 (橙·傳奇中型)",
        TalentTier::Core => "核心天賦",
        TalentTier::PlutoBrand => "至臻烙印",
    }
}

fn tier_badge_short(tier: TalentTier) -> &'static str {
    match tier {
        TalentTier::Minor => "魔法",
        TalentTier::Medium => "稀有",
        TalentTier::LegendaryMedium => "傳奇",
        TalentTier::Core => "核心",
        TalentTier::PlutoBrand => "烙印",
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let taken: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{}…", taken)
    } else {
        taken
    }
}

fn gallery_shape_color(kind: SlateKind) -> egui::Color32 {
    match kind {
        SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile => {
            egui::Color32::from_rgb(122, 138, 255)
        }
        SlateKind::SixGodZ
        | SlateKind::SixGodL
        | SlateKind::SixGodT
        | SlateKind::SixGodSquare => egui::Color32::from_rgb(168, 108, 255),
        SlateKind::PedigreeOfGods
        | SlateKind::CornerOfDivinity
        | SlateKind::VoidRift
        | SlateKind::WhereStarsGather => egui::Color32::from_rgb(245, 212, 66),
        SlateKind::FallingStarlight => egui::Color32::from_rgb(242, 184, 120),
        SlateKind::MothFire => egui::Color32::from_rgb(232, 152, 34),
        SlateKind::PrairieFire => egui::Color32::from_rgb(238, 158, 174),
    }
}

/// 回傳 (底色, 高光, 高反差互補外框色)：每種石板外框皆取自其貼圖主色調的高對比互補色，避免同色系相鄰混淆
fn placed_slate_palette(slate: &PlacedSlate) -> (egui::Color32, egui::Color32, egui::Color32) {
    match slate.kind {
        // 深藍骷髏底 → 互補高反差亮金黃外框
        SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile => (
            egui::Color32::from_rgb(36, 40, 86),
            egui::Color32::from_rgb(98, 114, 210),
            egui::Color32::from_rgb(255, 208, 40),
        ),
        SlateKind::SixGodZ
        | SlateKind::SixGodL
        | SlateKind::SixGodT
        | SlateKind::SixGodSquare => match slate.god {
            // 紅底 → 互補薄荷青
            GodKind::Might => (
                egui::Color32::from_rgb(96, 28, 26),
                egui::Color32::from_rgb(184, 62, 46),
                egui::Color32::from_rgb(48, 238, 196),
            ),
            // 綠底 → 互補珊瑚洋紅
            GodKind::Hunting => (
                egui::Color32::from_rgb(24, 78, 54),
                egui::Color32::from_rgb(56, 162, 108),
                egui::Color32::from_rgb(255, 86, 146),
            ),
            // 深藍底 → 互補亮金黃
            GodKind::Knowledge => (
                egui::Color32::from_rgb(24, 54, 110),
                egui::Color32::from_rgb(60, 134, 216),
                egui::Color32::from_rgb(255, 206, 54),
            ),
            // 橘底 → 互補天青藍
            GodKind::War => (
                egui::Color32::from_rgb(112, 38, 18),
                egui::Color32::from_rgb(208, 86, 36),
                egui::Color32::from_rgb(48, 208, 255),
            ),
            // 深紫底 → 互補萊姆黃綠
            GodKind::Deception => (
                egui::Color32::from_rgb(66, 28, 96),
                egui::Color32::from_rgb(142, 74, 196),
                egui::Color32::from_rgb(186, 245, 58),
            ),
            // 青銅藍灰底 → 互補亮橘紅
            GodKind::Machines => (
                egui::Color32::from_rgb(44, 74, 86),
                egui::Color32::from_rgb(174, 144, 66),
                egui::Color32::from_rgb(255, 118, 48),
            ),
        },
        // 粉白花朵星雲底 → 互補深翡翠綠外框
        SlateKind::PrairieFire => (
            egui::Color32::from_rgb(118, 42, 68),
            egui::Color32::from_rgb(214, 118, 148),
            egui::Color32::from_rgb(0, 184, 112),
        ),
        // 金黃人像底 → 互補鮮豔緋紅洋紅外框
        SlateKind::PedigreeOfGods => (
            egui::Color32::from_rgb(122, 54, 24),
            egui::Color32::from_rgb(218, 148, 44),
            egui::Color32::from_rgb(245, 42, 118),
        ),
        // 橘金星雲底 → 互補高對比青綠外框
        SlateKind::MothFire => (
            egui::Color32::from_rgb(126, 60, 16),
            egui::Color32::from_rgb(224, 128, 34),
            egui::Color32::from_rgb(0, 232, 212),
        ),
        // 黃暖星雲底（群星輝隕）→ 互補亮寶藍外框（與神性一角的電紫明顯區隔）
        SlateKind::FallingStarlight => (
            egui::Color32::from_rgb(56, 82, 108),
            egui::Color32::from_rgb(128, 174, 214),
            egui::Color32::from_rgb(36, 132, 255),
        ),
        // 黃暖星雲底（神性一角）→ 互補鮮明電光紫外框
        SlateKind::CornerOfDivinity => (
            egui::Color32::from_rgb(118, 92, 26),
            egui::Color32::from_rgb(216, 176, 58),
            egui::Color32::from_rgb(156, 76, 255),
        ),
        // 黃暖星雲底（寰空神隙 / 眾星歸所）→ 互補亮洋紅紫外框
        _ => (
            egui::Color32::from_rgb(118, 92, 26),
            egui::Color32::from_rgb(216, 176, 58),
            egui::Color32::from_rgb(232, 56, 224),
        ),
    }
}

pub fn tier_diamond_color(tier: TalentTier) -> egui::Color32 {
    match tier {
        TalentTier::Minor => ARCANE_CYAN,
        TalentTier::Medium => RARITY_PRECIOUS,
        TalentTier::LegendaryMedium => RARITY_LEGENDARY,
        TalentTier::Core => egui::Color32::from_rgb(245, 78, 86),
        TalentTier::PlutoBrand => egui::Color32::from_rgb(138, 158, 255),
    }
}

/// 繪製單塊石板在石板庫卡片中的精簡俄羅斯方塊形狀圖示
fn paint_mini_shape(painter: &egui::Painter, rect: egui::Rect, kind: SlateKind, dimmed: bool) {
    let cells = kind.base_cells(0);
    let max_x = cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
    let max_y = cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
    let pad = 8.0_f32;
    let avail_w = (rect.width() - pad * 2.0).max(16.0);
    let avail_h = (rect.height() - pad * 2.0).max(16.0);
    let cell_sz = (avail_w / max_x as f32)
        .min(avail_h / max_y as f32)
        .clamp(6.0, 15.0);
    let total_w = cell_sz * max_x as f32;
    let total_h = cell_sz * max_y as f32;
    let origin = egui::pos2(
        rect.center().x - total_w * 0.5,
        rect.center().y - total_h * 0.5,
    );
    let col = if dimmed {
        gallery_shape_color(kind).gamma_multiply(0.32)
    } else {
        gallery_shape_color(kind)
    };
    for (cx, cy) in cells {
        let r = egui::Rect::from_min_size(
            egui::pos2(
                origin.x + cx as f32 * cell_sz,
                origin.y + cy as f32 * cell_sz,
            ),
            egui::vec2(cell_sz - 1.0, cell_sz - 1.0),
        );
        painter.rect_filled(r, egui::Rounding::same(1.5), col);
    }
}

/// 繪製鍛造金屬板質感 ＋ 真實 91TOB WebP 石板貼圖（無圓氣泡）
#[allow(clippy::too_many_arguments)]
fn paint_metallic_slate_cell(
    ui: &egui::Ui,
    rect: egui::Rect,
    tex: Option<&egui::TextureHandle>,
    uv: egui::Rect,
    base: egui::Color32,
    highlight: egui::Color32,
    alpha_scale: f32,
    boosted_by_trial: bool,
    projected_by_taint: bool,
) {
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::Rounding::same(2.0),
        base.gamma_multiply(alpha_scale),
    );

    if let Some(texture) = tex {
        let tint = if alpha_scale < 0.99 {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, (alpha_scale * 255.0) as u8)
        } else {
            egui::Color32::WHITE
        };
        egui::Image::new(texture)
            .uv(uv)
            .tint(tint)
            .rounding(egui::Rounding::same(2.0))
            .paint_at(ui, rect);
        painter.rect_filled(
            egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right(), rect.top() + rect.height() * 0.28),
            ),
            egui::Rounding::same(2.0),
            egui::Color32::from_rgba_unmultiplied(255, 248, 232, (22.0 * alpha_scale) as u8),
        );
    } else {
        let bands = 5;
        let band_h = rect.height() / bands as f32;
        for i in 0..bands {
            let t = i as f32 / (bands - 1) as f32;
            let strip = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 1.0, rect.top() + i as f32 * band_h),
                egui::vec2((rect.width() - 2.0).max(1.0), band_h),
            );
            let mix_col = if i == 0 {
                highlight.gamma_multiply(0.45 * alpha_scale)
            } else if i == 1 {
                highlight.gamma_multiply(0.22 * alpha_scale)
            } else {
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, ((t * 58.0) * alpha_scale) as u8)
            };
            painter.rect_filled(strip, egui::Rounding::ZERO, mix_col);
        }
        painter.line_segment(
            [
                egui::pos2(rect.left() + 5.0, rect.top() + 5.0),
                egui::pos2(rect.right() - 5.0, rect.bottom() - 5.0),
            ],
            egui::Stroke::new(1.0_f32, highlight.gamma_multiply(0.28 * alpha_scale)),
        );
    }

    let hi_stroke = egui::Stroke::new(
        1.0_f32,
        egui::Color32::from_rgba_unmultiplied(255, 245, 225, (75.0 * alpha_scale) as u8),
    );
    let sh_stroke = egui::Stroke::new(
        1.2_f32,
        egui::Color32::from_rgba_unmultiplied(6, 8, 12, (165.0 * alpha_scale) as u8),
    );
    painter.line_segment(
        [
            egui::pos2(rect.left() + 1.5, rect.top() + 1.5),
            egui::pos2(rect.right() - 1.5, rect.top() + 1.5),
        ],
        hi_stroke,
    );
    painter.line_segment(
        [
            egui::pos2(rect.left() + 1.5, rect.top() + 1.5),
            egui::pos2(rect.left() + 1.5, rect.bottom() - 1.5),
        ],
        hi_stroke,
    );
    painter.line_segment(
        [
            egui::pos2(rect.left() + 1.5, rect.bottom() - 1.5),
            egui::pos2(rect.right() - 1.5, rect.bottom() - 1.5),
        ],
        sh_stroke,
    );
    painter.line_segment(
        [
            egui::pos2(rect.right() - 1.5, rect.top() + 1.5),
            egui::pos2(rect.right() - 1.5, rect.bottom() - 1.5),
        ],
        sh_stroke,
    );

    let _ = (boosted_by_trial, projected_by_taint);
}

impl SlateEditorUiState {
    /// 渲染滿版精準 PX 計算的 91TOB 三欄式神格石板編輯器（填滿指定寬高且絕不超出邊界）
    #[allow(clippy::too_many_arguments)]
    pub fn show_full_editor_sized(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        icon_cache: &mut IconCache,
        status_message: &mut String,
        show_close_button: bool,
        target_w: f32,
        target_h: f32,
    ) -> bool {
        let mut request_close = false;
        let eval = evaluate_slate_board(board);

        if let Some(uid) = self.selected_uid {
            if board.get(uid).is_none() {
                self.selected_uid = None;
            }
        }

        let total_w = target_w.max(920.0).floor();
        let total_h = target_h.max(520.0).floor();

        // 精準像素切分三欄：左欄 220px 石板庫 + 中欄依高度自適應 6×6 棋盤 + 右欄填滿剩餘全部寬度
        let left_w = 220.0_f32;
        let header_h = 40.0_f32
            + if self.show_tips_popover { 42.0 } else { 0.0 }
            + if self.toast_message.is_some() { 34.0 } else { 0.0 };
        let body_h = (total_h - header_h).max(440.0).floor();

        let max_board_by_h = (body_h - 86.0).max(310.0);
        let max_board_by_w = (total_w - left_w - 340.0 - SLATE_COL_GAP * 2.0 - 24.0).max(310.0);
        let board_limit = max_board_by_h.min(max_board_by_w).clamp(300.0, 488.0);
        let cell_sz = ((board_limit - 22.0 - 10.0) / BOARD_SIZE as f32)
            .floor()
            .clamp(46.0, 76.0);
        let board_px = cell_sz * BOARD_SIZE as f32 + 2.0 * (BOARD_SIZE as f32 - 1.0);
        let center_w = (board_px + 26.0).max(340.0).floor();
        let right_w = (total_w - left_w - center_w - SLATE_COL_GAP * 2.0)
            .max(300.0)
            .floor();

        ui.allocate_ui_with_layout(
            egui::vec2(total_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(total_w);
                ui.set_max_width(total_w);

                // ==================== TOP HEADER BAR ====================
                // Row 1: 標題 + 主要操作（保存/關閉），避免大字體時 5 顆按鈕同排擠壓
                ui.horizontal(|ui| {
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new("◆ 神格石板（91TOB 6×6 棋盤 · 編年史 1,246 條詞庫）")
                            .strong(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if show_close_button && ui.button("✖ 關閉").clicked() {
                            request_close = true;
                        }
                        let save_btn = egui::Button::new(
                            egui::RichText::new("💾 保存")
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .fill(EMBER_ORANGE);
                        if ui.add(save_btn).clicked() {
                            *status_message = format!(
                                "已保存神格石板配置：{} 塊石板，{} 條生效詞條（{} 條未生效）。",
                                board.slates.len(),
                                eval.active_entries.len(),
                                eval.inactive_entries.len()
                            );
                            request_close = true;
                        }
                    });
                });
                // Row 2: 匯入 / 匯出 / 擺盤技巧工具列（自動換行）
                ui.horizontal_wrapped(|ui| {
                    if ui.button("⬆ 匯入石板").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                        {
                            if let Ok(content) = std::fs::read_to_string(&path) {
                                if let Ok(loaded) = serde_json::from_str::<SlateBoard>(&content) {
                                    *board = loaded;
                                    self.selected_uid = None;
                                    self.clear_slot_searches();
                                    *status_message =
                                        format!("已匯入石板配置：{}", path.display());
                                } else {
                                    self.toast_message =
                                        Some("匯入失敗：JSON 格式不符合神格石板結構".to_string());
                                }
                            }
                        }
                    }
                    if ui.button("⬇ 匯出石板").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("tli_slates.json")
                            .save_file()
                        {
                            if let Ok(json) = serde_json::to_string_pretty(board) {
                                let _ = std::fs::write(&path, json);
                                *status_message = format!("已匯出石板配置至 {}", path.display());
                            }
                        }
                    }
                    if ui
                        .button("❓ 擺盤技巧")
                        .on_hover_text("點擊切換擺盤提示")
                        .clicked()
                    {
                        self.show_tips_popover = !self.show_tips_popover;
                    }
                });

                if self.show_tips_popover {
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(24, 34, 52))
                        .stroke(egui::Stroke::new(1.2_f32, ARCANE_CYAN))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.set_max_width(total_w - 20.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.colored_label(
                                    ARCANE_CYAN,
                                    "💡 小技巧：先擺邊上的大型石板（眾星歸所、神之譜系），最後再擺長條與 1×1 蛾火。支援直接拖曳石板移動，點擊空白格返回總覽。",
                                );
                                if ui.small_button("知道了").clicked() {
                                    self.show_tips_popover = false;
                                }
                            });
                        });
                }

                if let Some(toast) = self.toast_message.clone() {
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(76, 28, 28))
                        .stroke(egui::Stroke::new(1.2_f32, RED_DOWN))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_max_width(total_w - 20.0);
                            ui.horizontal(|ui| {
                                ui.colored_label(RARITY_RARE, format!("⚠ {}", toast));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("✖").clicked() {
                                            self.toast_message = None;
                                        }
                                    },
                                );
                            });
                        });
                }

                ui.separator();

                // ==================== FULL-BLEED 3-COLUMN LAYOUT ====================
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = SLATE_COL_GAP;

                    // ---------- LEFT COLUMN: 石板庫 (220px × body_h) ----------
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(left_w);
                            ui.set_max_width(left_w);
                            egui::Frame::none()
                                .fill(BG_INNER_CARD)
                                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                                .rounding(egui::Rounding::same(8.0))
                                .inner_margin(egui::Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(left_w - 18.0);
                                    ui.set_max_width(left_w - 18.0);
                                    ui.set_min_height(body_h - 18.0);
                                    ui.strong(egui::RichText::new("石板庫").color(TEXT_LIGHT));
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        egui::RichText::new("點擊置入棋盤（14 種）").small(),
                                    );
                                    ui.add_space(5.0);

                                    egui::ScrollArea::vertical()
                                        .id_salt("slate_library_scroll")
                                        .max_height((body_h - 68.0).max(260.0))
                                        .show(ui, |ui| {
                                            let card_w = 90.0_f32;
                                            let card_h = 80.0_f32;
                                            egui::Grid::new("slate_library_2col")
                                                .spacing([6.0, 6.0])
                                                .show(ui, |ui| {
                                                    for (idx, &kind) in
                                                        SlateKind::all().iter().enumerate()
                                                    {
                                                        let disabled =
                                                            board.can_add_kind(kind).is_err();
                                                        let count = board.count_kind(kind);
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            egui::vec2(card_w, card_h),
                                                            egui::Sense::click(),
                                                        );
                                                        let hovered =
                                                            resp.hovered() && !disabled;
                                                        ui.painter().rect(
                                                            rect,
                                                            egui::Rounding::same(6.0),
                                                            if disabled {
                                                                egui::Color32::from_rgb(12, 15, 22)
                                                            } else if hovered {
                                                                egui::Color32::from_rgb(28, 36, 52)
                                                            } else {
                                                                BG_PANEL_DARK
                                                            },
                                                            egui::Stroke::new(
                                                                if hovered { 1.6_f32 } else { 1.0_f32 },
                                                                if hovered {
                                                                    ARCANE_CYAN
                                                                } else if disabled {
                                                                    STEEL_DARK
                                                                } else {
                                                                    STEEL_BORDER
                                                                },
                                                            ),
                                                        );

                                                        let icon_rect = egui::Rect::from_min_max(
                                                            rect.min,
                                                            egui::pos2(
                                                                rect.right(),
                                                                rect.bottom() - 18.0,
                                                            ),
                                                        );
                                                        paint_mini_shape(
                                                            ui.painter(),
                                                            icon_rect,
                                                            kind,
                                                            disabled,
                                                        );

                                                        ui.painter().text(
                                                            egui::pos2(
                                                                rect.center().x,
                                                                rect.bottom() - 9.0,
                                                            ),
                                                            egui::Align2::CENTER_CENTER,
                                                            kind.short_label_zh(),
                                                            scaled_font(ui, 10.0),
                                                            if disabled {
                                                                TEXT_MUTED
                                                            } else {
                                                                TEXT_LIGHT
                                                            },
                                                        );

                                                        if count > 0 {
                                                            let badge_text = match kind.max_count()
                                                            {
                                                                Some(lim) => {
                                                                    format!("{}/{}", count, lim)
                                                                }
                                                                None => format!("×{}", count),
                                                            };
                                                            ui.painter().text(
                                                                egui::pos2(
                                                                    rect.right() - 4.0,
                                                                    rect.top() + 8.0,
                                                                ),
                                                                egui::Align2::RIGHT_CENTER,
                                                                badge_text,
                                                                scaled_font(ui, 9.5),
                                                                if disabled {
                                                                    RED_DOWN
                                                                } else {
                                                                    EMBER_GOLD
                                                                },
                                                            );
                                                        }

                                                        let tip = if disabled {
                                                            format!(
                                                                "{}（已達置入上限或冥王互斥）",
                                                                kind.name_zh()
                                                            )
                                                        } else {
                                                            format!("點擊置入：{}", kind.name_zh())
                                                        };
                                                        if resp.on_hover_text(tip).clicked() {
                                                            match board.try_add_slate(kind) {
                                                                Ok(uid) => {
                                                                    self.selected_uid = Some(uid);
                                                                    self.clear_slot_searches();
                                                                    self.toast_message = None;
                                                                    *status_message = format!(
                                                                        "已置入神格石板：{}",
                                                                        kind.name_zh()
                                                                    );
                                                                }
                                                                Err(err) => {
                                                                    self.toast_message = Some(err);
                                                                }
                                                            }
                                                        }

                                                        if (idx + 1) % 2 == 0 {
                                                            ui.end_row();
                                                        }
                                                    }
                                                });
                                        });
                                });
                        },
                    );

                    // ---------- CENTER COLUMN: 6×6 Octagonal Board ----------
                    ui.allocate_ui_with_layout(
                        egui::vec2(center_w, body_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(center_w);
                            ui.set_max_width(center_w);
                            self.show_center_board(
                                ui,
                                board,
                                &eval,
                                icon_cache,
                                cell_sz,
                                center_w,
                                status_message,
                            );
                        },
                    );

                    // ---------- RIGHT COLUMN: Full-height Overview / Slate Editor ----------
                    ui.allocate_ui_with_layout(
                        egui::vec2(right_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(right_w);
                            ui.set_max_width(right_w);
                            egui::Frame::none()
                                .fill(BG_INNER_CARD)
                                .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                                .rounding(egui::Rounding::same(8.0))
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    let inner_w = (right_w - 22.0).max(260.0);
                                    let inner_h = (body_h - 22.0).max(400.0);
                                    ui.set_min_width(inner_w);
                                    ui.set_max_width(inner_w);
                                    ui.set_min_height(inner_h);
                                    if let Some(uid) = self.selected_uid {
                                        self.show_right_slate_editor(
                                            ui,
                                            board,
                                            &eval,
                                            uid,
                                            inner_w,
                                            inner_h,
                                            status_message,
                                        );
                                    } else {
                                        self.show_right_overview(
                                            ui,
                                            board,
                                            &eval,
                                            inner_w,
                                            inner_h,
                                            status_message,
                                        );
                                    }
                                });
                        },
                    );
                });
            },
        );

        request_close
    }

    #[allow(clippy::too_many_arguments)]
    fn show_center_board(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        icon_cache: &mut IconCache,
        cell_sz: f32,
        center_w: f32,
        status_message: &mut String,
    ) {
        let gap = 4.0_f32;
        let board_px = cell_sz * BOARD_SIZE as f32 + gap * (BOARD_SIZE as f32 - 1.0);

        egui::Frame::none()
            .fill(egui::Color32::from_rgb(7, 9, 13))
            .stroke(egui::Stroke::new(1.4_f32, BRONZE_BORDER.gamma_multiply(0.75)))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                let (board_rect, resp) = ui.allocate_exact_size(
                    egui::vec2(board_px, board_px),
                    egui::Sense::click_and_drag(),
                );

                let cell_rect_at = |x: i32, y: i32| -> egui::Rect {
                    egui::Rect::from_min_size(
                        egui::pos2(
                            board_rect.left() + x as f32 * (cell_sz + gap),
                            board_rect.top() + y as f32 * (cell_sz + gap),
                        ),
                        egui::vec2(cell_sz, cell_sz),
                    )
                };

                let pos_to_cell = |pos: egui::Pos2| -> Option<(i32, i32)> {
                    let rx = pos.x - board_rect.left();
                    let ry = pos.y - board_rect.top();
                    if rx < 0.0 || ry < 0.0 || rx >= board_px || ry >= board_px {
                        return None;
                    }
                    let cx = (rx / (cell_sz + gap)).floor() as i32;
                    let cy = (ry / (cell_sz + gap)).floor() as i32;
                    if (0..BOARD_SIZE as i32).contains(&cx) && (0..BOARD_SIZE as i32).contains(&cy)
                    {
                        Some((cx, cy))
                    } else {
                        None
                    }
                };

                // 1. Paint 6×6 forged-steel socket background
                {
                    let painter = ui.painter();
                    for y in 0..BOARD_SIZE as i32 {
                        for x in 0..BOARD_SIZE as i32 {
                            let r = cell_rect_at(x, y);
                            if !is_playable_cell(x, y) {
                                painter.rect_filled(
                                    r,
                                    egui::Rounding::same(1.0),
                                    egui::Color32::from_rgb(4, 5, 8),
                                );
                            } else {
                                let is_trial_line = eval.trial_line_cells.contains(&(x, y));
                                let fill = if is_trial_line {
                                    egui::Color32::from_rgb(40, 58, 86)
                                } else {
                                    egui::Color32::from_rgb(45, 56, 74)
                                };
                                painter.rect_filled(r, egui::Rounding::same(3.0), fill);
                                painter.rect_stroke(
                                    r.shrink(0.5),
                                    egui::Rounding::same(3.0),
                                    egui::Stroke::new(
                                        1.0_f32,
                                        if is_trial_line {
                                            ARCANE_CYAN.gamma_multiply(0.65)
                                        } else {
                                            egui::Color32::from_rgb(28, 36, 48)
                                        },
                                    ),
                                );
                            }
                        }
                    }
                }

                // 2. Paint placed slates with real 91TOB textures + forged-metal bevels
                for s in &board.slates {
                    let is_selected = self.selected_uid == Some(s.uid);
                    let is_dragging = self.dragging_uid == Some(s.uid);
                    let is_invalid = eval.invalid_slate_reasons.contains_key(&s.uid);
                    let alpha_scale = if is_dragging {
                        0.35_f32
                    } else if is_invalid {
                        0.45_f32
                    } else {
                        1.0_f32
                    };
                    let (base, highlight, mut border) = placed_slate_palette(s);
                    if is_invalid {
                        border = egui::Color32::from_rgb(235, 64, 64);
                    }
                    let boosted = !is_invalid && eval.trial_boosted_uids.contains(&s.uid);
                    let projected = !is_invalid && eval.taint_projected_uids.contains(&s.uid);
                    let cells = s.world_cells();

                    let min_x = cells.iter().map(|c| c.0).min().unwrap_or(0);
                    let max_x = cells.iter().map(|c| c.0).max().unwrap_or(0);
                    let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
                    let max_y = cells.iter().map(|c| c.1).max().unwrap_or(0);
                    let span_x = (max_x - min_x + 1).max(1) as f32;
                    let span_y = (max_y - min_y + 1).max(1) as f32;

                    let tex_url = slate_texture_url(s.kind, s.god);
                    let tex_opt = icon_cache.get_or_request(ui.ctx(), tex_url).cloned();

                    // 第一趟：繪製同一塊石板的格子，並在同石板相鄰內側無縫橋接 gap，讓每塊石板融為單一整體；
                    // 不同石板之間保留完整的 4px 深色溝槽，一眼就能看出邊界！
                    let bridge = gap * 0.5 + 0.5;
                    for &(cx, cy) in &cells {
                        let r = cell_rect_at(cx, cy);
                        let has_top = cells.contains(&(cx, cy - 1));
                        let has_bottom = cells.contains(&(cx, cy + 1));
                        let has_left = cells.contains(&(cx - 1, cy));
                        let has_right = cells.contains(&(cx + 1, cy));
                        let fill_r = egui::Rect::from_min_max(
                            egui::pos2(
                                r.left() - if has_left { bridge } else { 0.0 },
                                r.top() - if has_top { bridge } else { 0.0 },
                            ),
                            egui::pos2(
                                r.right() + if has_right { bridge } else { 0.0 },
                                r.bottom() + if has_bottom { bridge } else { 0.0 },
                            ),
                        );
                        let uv = if s.kind.is_pluto() {
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
                        } else {
                            let u0 = (cx - min_x) as f32 / span_x;
                            let v0 = (cy - min_y) as f32 / span_y;
                            let u1 = (cx - min_x + 1) as f32 / span_x;
                            let v1 = (cy - min_y + 1) as f32 / span_y;
                            egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1))
                        };

                        paint_metallic_slate_cell(
                            ui,
                            fill_r,
                            tex_opt.as_ref(),
                            uv,
                            base,
                            highlight,
                            alpha_scale,
                            boosted,
                            projected,
                        );
                    }

                    // 第二趟：僅在石板「最外圍輪廓」繪製深黑溝槽底框 ＋ 高反差互補外框（保留各石板自身互補色，不因審判強化而覆寫成同色）
                    {
                        let painter = ui.painter();
                        let outer_col = if is_selected {
                            egui::Color32::WHITE
                        } else {
                            border
                        };
                        let outer_w = if is_selected { 3.6_f32 } else { 2.8_f32 };
                        let halo_w = outer_w + 2.4_f32;
                        let halo_stroke = egui::Stroke::new(
                            halo_w,
                            egui::Color32::from_rgba_unmultiplied(5, 7, 12, (242.0 * alpha_scale) as u8),
                        );
                        let outer_stroke = egui::Stroke::new(outer_w, outer_col.gamma_multiply(alpha_scale));
                        let mut edges: Vec<[egui::Pos2; 2]> = Vec::new();
                        for &(cx, cy) in &cells {
                            let r = cell_rect_at(cx, cy);
                            let has_top = cells.contains(&(cx, cy - 1));
                            let has_bottom = cells.contains(&(cx, cy + 1));
                            let has_left = cells.contains(&(cx - 1, cy));
                            let has_right = cells.contains(&(cx + 1, cy));
                            let lx = r.left() - if has_left { bridge } else { 0.0 };
                            let rx = r.right() + if has_right { bridge } else { 0.0 };
                            let ty = r.top() - if has_top { bridge } else { 0.0 };
                            let by = r.bottom() + if has_bottom { bridge } else { 0.0 };
                            if !has_top {
                                edges.push([egui::pos2(lx, ty), egui::pos2(rx, ty)]);
                            }
                            if !has_bottom {
                                edges.push([egui::pos2(lx, by), egui::pos2(rx, by)]);
                            }
                            if !has_left {
                                edges.push([egui::pos2(lx, ty), egui::pos2(lx, by)]);
                            }
                            if !has_right {
                                edges.push([egui::pos2(rx, ty), egui::pos2(rx, by)]);
                            }
                        }
                        for seg in &edges {
                            painter.line_segment(*seg, halo_stroke);
                        }
                        for seg in &edges {
                            painter.line_segment(*seg, outer_stroke);
                        }
                    }

                    if let Some(&(fx, fy)) = cells.first() {
                        let r = cell_rect_at(fx, fy);
                        let badge = if s.kind.is_six_god() {
                            s.god.short_zh().to_string()
                        } else {
                            s.kind.short_label_zh().to_string()
                        };
                        let pill = egui::Rect::from_center_size(
                            egui::pos2(r.center().x, r.bottom() - 10.0),
                            egui::vec2((r.width() - 6.0).clamp(36.0, 62.0), 16.0),
                        );
                        ui.painter().rect_filled(
                            pill,
                            egui::Rounding::same(3.0),
                            egui::Color32::from_rgba_unmultiplied(10, 12, 18, 215),
                        );
                        ui.painter().text(
                            pill.center(),
                            egui::Align2::CENTER_CENTER,
                            badge,
                            scaled_font(ui, 10.0),
                            egui::Color32::from_rgba_unmultiplied(
                                245,
                                242,
                                230,
                                if is_dragging { 90 } else { 245 },
                            ),
                        );

                        // 審判連線強化角標（左上角高亮度青藍標籤，內縮避免被外框裁切）
                        if let Some(&bpct) = eval.trial_boost_pct_by_uid.get(&s.uid) {
                            let lbl = if (bpct - bpct.round()).abs() < 1e-4 {
                                format!("+{:.0}%", bpct)
                            } else {
                                format!("+{:.1}%", bpct)
                            };
                            let b_pill = egui::Rect::from_min_size(
                                egui::pos2(r.left() + 4.5, r.top() + 4.5),
                                egui::vec2(42.0, 15.0),
                            );
                            ui.painter().rect_filled(
                                b_pill,
                                egui::Rounding::same(3.0),
                                egui::Color32::from_rgba_unmultiplied(10, 12, 20, 245),
                            );
                            ui.painter().rect_stroke(
                                b_pill,
                                egui::Rounding::same(3.0),
                                egui::Stroke::new(1.2_f32, egui::Color32::WHITE),
                            );
                            ui.painter().text(
                                b_pill.center(),
                                egui::Align2::CENTER_CENTER,
                                lbl,
                                scaled_font(ui, 9.5),
                                egui::Color32::from_rgb(255, 226, 72),
                            );
                        } else if projected {
                            let p_pill = egui::Rect::from_min_size(
                                egui::pos2(r.left() + 3.0, r.top() + 3.0),
                                egui::vec2(28.0, 15.0),
                            );
                            ui.painter().rect_filled(
                                p_pill,
                                egui::Rounding::same(3.0),
                                egui::Color32::from_rgba_unmultiplied(36, 12, 52, 230),
                            );
                            ui.painter().rect_stroke(
                                p_pill,
                                egui::Rounding::same(3.0),
                                egui::Stroke::new(1.0_f32, RARITY_PRECIOUS),
                            );
                            ui.painter().text(
                                p_pill.center(),
                                egui::Align2::CENTER_CENTER,
                                "侵染",
                                scaled_font(ui, 9.0),
                                RARITY_PRECIOUS,
                            );
                        }

                        // 複製型石板：左上角顯示複製方向箭頭，右上角顯示已複製詞條數角標
                        let is_copy_slate = matches!(
                            s.kind,
                            SlateKind::MothFire
                                | SlateKind::PrairieFire
                                | SlateKind::VoidRift
                                | SlateKind::WhereStarsGather
                        );
                        if is_copy_slate {
                            if matches!(s.kind, SlateKind::MothFire | SlateKind::VoidRift) {
                                let dir_pill = egui::Rect::from_min_size(
                                    egui::pos2(r.left() + 3.0, r.top() + 3.0),
                                    egui::vec2(16.0, 15.0),
                                );
                                ui.painter().rect_filled(
                                    dir_pill,
                                    egui::Rounding::same(3.0),
                                    egui::Color32::from_rgba_unmultiplied(12, 16, 26, 215),
                                );
                                ui.painter().text(
                                    dir_pill.center(),
                                    egui::Align2::CENTER_CENTER,
                                    s.copy_dir.arrow_zh(),
                                    scaled_font(ui, 11.0),
                                    EMBER_GOLD,
                                );
                            }

                            let copied_all = eval.copied_entries_for(s.uid);
                            let active_cnt = eval.active_copied_count_for(s.uid);
                            let (cnt_txt, cnt_col) = if active_cnt > 0 {
                                (format!("+{}", active_cnt), GREEN_UP)
                            } else if !copied_all.is_empty() {
                                ("限1".to_string(), EMBER_ORANGE)
                            } else {
                                ("0".to_string(), TEXT_MUTED)
                            };
                            let cnt_w = if cnt_txt.len() > 2 { 24.0 } else { 18.0 };
                            let cnt_pill = egui::Rect::from_min_size(
                                egui::pos2(r.right() - cnt_w - 3.0, r.top() + 3.0),
                                egui::vec2(cnt_w, 15.0),
                            );
                            ui.painter().rect_filled(
                                cnt_pill,
                                egui::Rounding::same(3.0),
                                egui::Color32::from_rgba_unmultiplied(12, 16, 26, 215),
                            );
                            ui.painter().text(
                                cnt_pill.center(),
                                egui::Align2::CENTER_CENTER,
                                cnt_txt,
                                scaled_font(ui, 9.5),
                                cnt_col,
                            );
                        }
                    }
                }

                // 2.2 連線生效覆蓋層（僅顯示冥王審判子嗣正交連線光束）
                {
                    let painter = ui.painter();

                    for s in &board.slates {
                        if s.kind != SlateKind::PlutoTrial {
                            continue;
                        }
                        let (filled, req) = s.pluto_brand_progress();
                        let activated = filled >= req && req > 0;
                        let nodes = s.world_cells();
                        for i in 0..nodes.len() {
                            for j in (i + 1)..nodes.len() {
                                let (x1, y1) = nodes[i];
                                let (x2, y2) = nodes[j];
                                if x1 == x2 || y1 == y2 {
                                    let p1 = cell_rect_at(x1, y1).center();
                                    let p2 = cell_rect_at(x2, y2).center();
                                    if activated {
                                        // 審判連線：深黑高反差外框 ＋ 純白核心光束（在任何石板色調上皆保持 21:1 最高對比）
                                        painter.line_segment(
                                            [p1, p2],
                                            egui::Stroke::new(
                                                7.2_f32,
                                                egui::Color32::from_rgba_unmultiplied(5, 7, 14, 240),
                                            ),
                                        );
                                        painter.line_segment(
                                            [p1, p2],
                                            egui::Stroke::new(3.0_f32, egui::Color32::WHITE),
                                        );
                                    } else {
                                        painter.line_segment(
                                            [p1, p2],
                                            egui::Stroke::new(
                                                3.6_f32,
                                                egui::Color32::from_rgba_unmultiplied(5, 7, 14, 160),
                                            ),
                                        );
                                        painter.line_segment(
                                            [p1, p2],
                                            egui::Stroke::new(1.6_f32, TEXT_MUTED.gamma_multiply(0.65)),
                                        );
                                    }
                                }
                            }
                        }
                        if activated {
                            for &(nx, ny) in &nodes {
                                let c = cell_rect_at(nx, ny).center();
                                painter.circle_filled(
                                    c,
                                    6.6_f32,
                                    egui::Color32::from_rgba_unmultiplied(5, 7, 14, 240),
                                );
                                painter.circle_filled(c, 4.6_f32, egui::Color32::from_rgb(255, 46, 84));
                                painter.circle_filled(c, 2.2_f32, egui::Color32::WHITE);
                            }
                        }
                    }
                }

                // 2.5 Hover tooltip on board for quick inspection of copied affixes
                if self.dragging_uid.is_none() && resp.hovered() {
                    if let Some(pos) = ui.ctx().pointer_hover_pos() {
                        if let Some((cx, cy)) = pos_to_cell(pos) {
                            if let Some(hover_uid) = board.slate_at_cell(cx, cy) {
                                if let Some(hs) = board.get(hover_uid) {
                                    let copied = eval.copied_entries_for(hover_uid);
                                    if !copied.is_empty()
                                        || matches!(
                                            hs.kind,
                                            SlateKind::MothFire
                                                | SlateKind::PrairieFire
                                                | SlateKind::VoidRift
                                                | SlateKind::WhereStarsGather
                                        )
                                    {
                                        egui::show_tooltip_at_pointer(
                                            ui.ctx(),
                                            ui.layer_id(),
                                            egui::Id::new("slate_board_copy_hover"),
                                            |ui| {
                                                ui.set_max_width(320.0);
                                                let title = if matches!(
                                                    hs.kind,
                                                    SlateKind::MothFire | SlateKind::VoidRift
                                                ) {
                                                    format!(
                                                        "{}（{} {}）",
                                                        hs.kind.name_zh(),
                                                        hs.copy_dir.arrow_zh(),
                                                        hs.copy_dir.label_zh()
                                                    )
                                                } else {
                                                    hs.kind.name_zh().to_string()
                                                };
                                                ui.colored_label(
                                                    EMBER_GOLD,
                                                    egui::RichText::new(title).strong(),
                                                );
                                                if copied.is_empty() {
                                                    ui.colored_label(
                                                        TEXT_MUTED,
                                                        "目前尚未複製到任何詞條（點擊查看詳情）",
                                                    );
                                                } else {
                                                    for entry in &copied {
                                                        let col = if entry.active {
                                                            tier_diamond_color(entry.tier)
                                                        } else {
                                                            EMBER_ORANGE
                                                        };
                                                        let tag = if !entry.active {
                                                            " [未生效]"
                                                        } else if entry.parsed_dps_summary().is_some()
                                                        {
                                                            " [計入DPS]"
                                                        } else {
                                                            ""
                                                        };
                                                        ui.colored_label(
                                                            col,
                                                            format!(
                                                                "◆ {}{}",
                                                                truncate_chars(
                                                                    &entry.display_text,
                                                                    46
                                                                ),
                                                                tag
                                                            ),
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }

                // 3. Mouse Click & Drag-and-Drop Handling
                if resp.drag_started() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if let Some((cx, cy)) = pos_to_cell(pos) {
                            if let Some(uid) = board.slate_at_cell(cx, cy) {
                                if let Some(s) = board.get(uid) {
                                    self.selected_uid = Some(uid);
                                    self.dragging_uid = Some(uid);
                                    self.drag_grab_offset = (cx - s.x, cy - s.y);
                                    self.drag_hover_origin = Some((s.x, s.y));
                                }
                            }
                        }
                    }
                }

                if let Some(drag_uid) = self.dragging_uid {
                    if resp.dragged() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            if let Some((cx, cy)) = pos_to_cell(pos) {
                                let nx = cx - self.drag_grab_offset.0;
                                let ny = cy - self.drag_grab_offset.1;
                                self.drag_hover_origin = Some((nx, ny));
                            }
                        }
                    }

                    if let (Some(slate), Some((nx, ny))) =
                        (board.get(drag_uid), self.drag_hover_origin)
                    {
                        let preview_cells: Vec<(i32, i32)> = slate
                            .local_cells()
                            .into_iter()
                            .map(|(lx, ly)| (nx + lx, ny + ly))
                            .collect();
                        let valid = board.can_place_cells(&preview_cells, Some(drag_uid));
                        let (fill, stroke_col) = if valid {
                            (GREEN_UP.gamma_multiply(0.32), GREEN_UP)
                        } else {
                            (RED_DOWN.gamma_multiply(0.36), RED_DOWN)
                        };
                        let painter = ui.painter();
                        for &(px, py) in &preview_cells {
                            if (0..BOARD_SIZE as i32).contains(&px)
                                && (0..BOARD_SIZE as i32).contains(&py)
                            {
                                let r = cell_rect_at(px, py);
                                painter.rect(
                                    r,
                                    egui::Rounding::same(3.0),
                                    fill,
                                    egui::Stroke::new(2.0_f32, stroke_col),
                                );
                            }
                        }
                    }

                    if resp.drag_stopped() {
                        if let Some((nx, ny)) = self.drag_hover_origin {
                            if !board.try_move_to(drag_uid, nx, ny) {
                                self.toast_message =
                                    Some("目標位置超出邊界或與其他石板重疊，已自動復位".to_string());
                            } else {
                                self.toast_message = None;
                            }
                        }
                        self.dragging_uid = None;
                        self.drag_hover_origin = None;
                    }
                } else if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if let Some((cx, cy)) = pos_to_cell(pos) {
                            if let Some(uid) = board.slate_at_cell(cx, cy) {
                                if self.selected_uid != Some(uid) {
                                    self.clear_slot_searches();
                                }
                                self.selected_uid = Some(uid);
                            } else if is_playable_cell(cx, cy) {
                                self.selected_uid = None;
                            }
                        }
                    }
                }
            });

        ui.add_space(8.0);

        // ==================== BOTTOM ACTION TOOLBAR ====================
        if let Some(uid) = self.selected_uid {
            if let Some(slate) = board.get(uid).cloned() {
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_max_width(center_w - 18.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("⬆").on_hover_text("上移 1 格").clicked() {
                                let _ = board.try_move(uid, 0, -1);
                            }
                            if ui.button("⬇").on_hover_text("下移 1 格").clicked() {
                                let _ = board.try_move(uid, 0, 1);
                            }
                            if ui.button("⬅").on_hover_text("左移 1 格").clicked() {
                                let _ = board.try_move(uid, -1, 0);
                            }
                            if ui.button("➡").on_hover_text("右移 1 格").clicked() {
                                let _ = board.try_move(uid, 1, 0);
                            }

                            ui.separator();

                            if slate.kind.can_rotate() && ui.button("⟳ 旋轉").clicked() {
                                if !board.try_transform(
                                    uid,
                                    (slate.rotation + 1) % 4,
                                    slate.flip_h,
                                    slate.flip_v,
                                    slate.variant,
                                ) {
                                    self.toast_message =
                                        Some("周圍空間不足，無法旋轉此石板".to_string());
                                }
                            }
                            if slate.kind.can_flip_h() && ui.button("⇆ 水平翻轉").clicked() {
                                if !board.try_transform(
                                    uid,
                                    slate.rotation,
                                    !slate.flip_h,
                                    slate.flip_v,
                                    slate.variant,
                                ) {
                                    self.toast_message =
                                        Some("周圍空間不足，無法水平翻轉此石板".to_string());
                                }
                            }
                            if slate.kind.can_flip_v() && ui.button("⇅ 垂直翻轉").clicked() {
                                if !board.try_transform(
                                    uid,
                                    slate.rotation,
                                    slate.flip_h,
                                    !slate.flip_v,
                                    slate.variant,
                                ) {
                                    self.toast_message =
                                        Some("周圍空間不足，無法垂直翻轉此石板".to_string());
                                }
                            }

                            ui.separator();

                            let rm_btn = egui::Button::new(
                                egui::RichText::new("🗑 移除")
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(egui::Color32::from_rgb(152, 38, 42));
                            if ui.add(rm_btn).clicked() {
                                board.remove(uid);
                                self.selected_uid = None;
                                *status_message =
                                    format!("已從棋盤移除：{}", slate.kind.name_zh());
                            }
                        });
                    });
            }
        } else {
            ui.add(
                egui::Label::new(
                    egui::RichText::new("點擊左側石板置入 · 拖曳棋盤移動 · 點擊石板編輯詞條")
                        .small()
                        .color(TEXT_MUTED),
                )
                .wrap(),
            );
        }
    }

    /// 右欄模式 A：總覽面板（填滿右側全部寬度與高度）
    fn show_right_overview(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        inner_w: f32,
        inner_h: f32,
        status_message: &mut String,
    ) {
        ui.strong(egui::RichText::new("總覽").color(TEXT_LIGHT));
        ui.add_space(6.0);

        egui::Frame::none()
            .fill(BG_PANEL_DARK)
            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(8.0, 8.0))
            .show(ui, |ui| {
                ui.set_min_width((inner_w - 16.0).max(200.0));
                ui.set_max_width((inner_w - 16.0).max(200.0));
                ui.columns(3, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.colored_label(
                            GREEN_UP,
                            egui::RichText::new(format!("{}", eval.active_entries.len()))
                                .heading()
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("已生效").small());
                    });
                    cols[1].vertical_centered(|ui| {
                        ui.colored_label(
                            if eval.inactive_entries.is_empty() {
                                TEXT_LIGHT
                            } else {
                                EMBER_ORANGE
                            },
                            egui::RichText::new(format!("{}", eval.inactive_entries.len()))
                                .heading()
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("未生效").small());
                    });
                    cols[2].vertical_centered(|ui| {
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new(format!("{}", board.slates.len()))
                                .heading()
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("已置入石板").small());
                    });
                });
            });

        ui.add_space(8.0);

        if !eval.warnings.is_empty() {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(46, 18, 22))
                .stroke(egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(220, 65, 65)))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(7.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(200.0));
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 110, 110),
                        egui::RichText::new(format!("⚠ 偵測到 {} 項盤面違規（已停用不計入 DPS）", eval.warnings.len()))
                            .strong()
                            .size(scaled_size(ui, 11.5)),
                    );
                    for w in eval.warnings.iter().take(4) {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("• {}", w))
                                    .color(egui::Color32::from_rgb(248, 195, 195))
                                    .size(scaled_size(ui, 10.5)),
                            )
                            .wrap(),
                        );
                    }
                    if eval.warnings.len() > 4 {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!("… 以及其餘 {} 項違規", eval.warnings.len() - 4))
                                .size(scaled_size(ui, 10.0)),
                        );
                    }
                });
            ui.add_space(6.0);
        }

        let list_h = (inner_h - if eval.warnings.is_empty() { 154.0 } else { 240.0 }).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("slate_overview_scroll")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width((inner_w - 12.0).max(200.0));
                ui.strong(format!("生效詞條 ({})", eval.active_entries.len()));
                ui.add_space(4.0);
                if eval.active_entries.is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("（尚未配置天賦詞條，點擊棋盤上的石板開始打造）")
                                .color(TEXT_MUTED),
                        )
                        .wrap(),
                    );
                } else {
                    for entry in &eval.active_entries {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.set_min_width((inner_w - 30.0).max(180.0));
                                ui.set_max_width((inner_w - 30.0).max(180.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(tier_diamond_color(entry.tier), "◆");
                                    // 將 [審判 +52% → 實得 +2] / [複製] 等動態標記拆色高亮，避免整行白字看不出強化
                                    if let Some((base_txt, tag_tail)) = entry.display_text.split_once(" [") {
                                        let full_tag = format!("[{}", tag_tail);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(base_txt).color(TEXT_LIGHT),
                                            )
                                            .wrap(),
                                        );
                                        if let Some((trial_part, eff_part)) = full_tag.split_once(" → ") {
                                            ui.colored_label(
                                                ARCANE_CYAN,
                                                egui::RichText::new(trial_part).strong(),
                                            );
                                            let eff_col = if eff_part.contains("+2")
                                                || eff_part.contains("+3")
                                                || eff_part.contains("+4")
                                            {
                                                GREEN_UP
                                            } else {
                                                EMBER_GOLD
                                            };
                                            ui.colored_label(
                                                eff_col,
                                                egui::RichText::new(format!("→ {}", eff_part)).strong(),
                                            );
                                        } else {
                                            let tag_col = if full_tag.contains("審判自身烙印") {
                                                EMBER_ORANGE
                                            } else if full_tag.contains("審判") {
                                                ARCANE_CYAN
                                            } else if full_tag.contains("複製") {
                                                EMBER_GOLD
                                            } else {
                                                TEXT_MUTED
                                            };
                                            ui.colored_label(
                                                tag_col,
                                                egui::RichText::new(full_tag).strong(),
                                            );
                                        }
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&entry.display_text)
                                                    .color(TEXT_LIGHT),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                            });
                        ui.add_space(3.0);
                    }
                }

                if !eval.inactive_entries.is_empty() {
                    ui.add_space(10.0);
                    ui.colored_label(
                        EMBER_ORANGE,
                        egui::RichText::new(format!(
                            "未生效詞條 ({})",
                            eval.inactive_entries.len()
                        ))
                        .strong(),
                    );
                    ui.add_space(4.0);
                    for entry in &eval.inactive_entries {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(44, 24, 18))
                            .stroke(egui::Stroke::new(
                                1.2_f32,
                                EMBER_ORANGE.gamma_multiply(0.75),
                            ))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.set_min_width((inner_w - 30.0).max(180.0));
                                ui.set_max_width((inner_w - 30.0).max(180.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(tier_diamond_color(entry.tier), "◆");
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&entry.display_text)
                                                .color(TEXT_LIGHT),
                                        )
                                        .wrap(),
                                    );
                                });
                                if let Some(reason) = &entry.inactive_reason {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "↳ {} ({})",
                                                reason, entry.source_label
                                            ))
                                            .small()
                                            .color(RARITY_RARE),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        ui.add_space(3.0);
                    }
                }
            });

        ui.add_space(8.0);

        if self.confirm_clear_all {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(56, 20, 22))
                .stroke(egui::Stroke::new(1.2_f32, RED_DOWN))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("確認要清空所有神格石板與詞綴？").color(TEXT_LIGHT),
                        )
                        .wrap(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("✔ 確認清空").clicked() {
                            board.slates.clear();
                            self.selected_uid = None;
                            self.clear_slot_searches();
                            self.confirm_clear_all = false;
                            *status_message = "已清空所有神格石板。".to_string();
                        }
                        if ui.button("取消").clicked() {
                            self.confirm_clear_all = false;
                        }
                    });
                });
        } else {
            let clear_btn = egui::Button::new(
                egui::RichText::new("清空所有石板")
                    .color(egui::Color32::from_rgb(255, 200, 200))
                    .strong(),
            )
            .fill(egui::Color32::from_rgb(76, 24, 28))
            .stroke(egui::Stroke::new(1.0_f32, RED_DOWN.gamma_multiply(0.5)))
            .min_size(egui::vec2((inner_w - 4.0).max(160.0), 32.0));
            if ui.add_enabled(!board.slates.is_empty(), clear_btn).clicked() {
                if board.has_any_configured_affixes() {
                    self.confirm_clear_all = true;
                } else {
                    board.slates.clear();
                    self.selected_uid = None;
                    self.clear_slot_searches();
                }
            }
        }
    }

    /// 右欄模式 B：單塊石板打造與詞綴編輯面板（每個下拉選單內建即時搜尋！）
    #[allow(clippy::too_many_arguments)]
    fn show_right_slate_editor(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        uid: u64,
        inner_w: f32,
        inner_h: f32,
        status_message: &mut String,
    ) {
        let Some(slate_snap) = board.get(uid).cloned() else {
            self.selected_uid = None;
            return;
        };

        ui.horizontal(|ui| {
            ui.colored_label(
                EMBER_GOLD,
                egui::RichText::new(slate_snap.kind.name_zh()).strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("← 返回總覽").clicked() {
                    self.selected_uid = None;
                }
            });
        });

        if let Some(&boost_pct) = eval.trial_boost_pct_by_uid.get(&uid) {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("⚡ 受到「冥王：審判」連線增幅：詞綴效果 +{:.0}%", boost_pct))
                        .color(ARCANE_CYAN),
                )
                .wrap(),
            );
        }
        if let Some(&ratio) = eval.taint_ratio_by_uid.get(&uid) {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("🌑 受到「冥王：浸染」投影：承接 {:.0}% 烙印天賦", ratio * 100.0))
                        .color(egui::Color32::from_rgb(178, 138, 255)),
                )
                .wrap(),
            );
        }
        ui.separator();

        let combo_w = (inner_w - 20.0).max(200.0);
        egui::ScrollArea::vertical()
            .id_salt("slate_editor_right_scroll")
            .max_height((inner_h - 54.0).max(260.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width((inner_w - 12.0).max(200.0));

                // 1. Six Gods selector (switching God RESETS currently selected affixes!)
                if slate_snap.kind.is_six_god() {
                    ui.strong("選擇六神神系（切換將自動重置本板詞條）：");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for &g in GodKind::all() {
                            let active = slate_snap.god == g;
                            let btn = egui::Button::new(
                                egui::RichText::new(g.label_zh()).color(if active {
                                    egui::Color32::WHITE
                                } else {
                                    TEXT_LIGHT
                                }),
                            )
                            .fill(if active {
                                egui::Color32::from_rgb(76, 38, 24)
                            } else {
                                BG_PANEL_DARK
                            })
                            .stroke(egui::Stroke::new(
                                1.2_f32,
                                if active { EMBER_ORANGE } else { STEEL_BORDER },
                            ));
                            if ui.add(btn).clicked() {
                                if let Some(s) = board.get_mut(uid) {
                                    if s.set_god_and_reset_talents(g) {
                                        self.clear_slot_searches();
                                        *status_message = format!(
                                            "已切換為【{}】，並自動重置該石板詞條。",
                                            g.label_zh()
                                        );
                                    }
                                }
                            }
                        }
                    });
                    ui.add_space(8.0);
                }

                // 2. Pluto Divinity status card + variant selector
                if slate_snap.kind.is_pluto() {
                    let (filled, req) = slate_snap.pluto_brand_progress();
                    let activated = if slate_snap.kind == SlateKind::PlutoExile {
                        eval.exile_activated
                    } else {
                        filled >= req && req > 0
                    };
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(24, 28, 56))
                        .stroke(egui::Stroke::new(
                            1.3_f32,
                            if activated { ARCANE_CYAN } else { STEEL_BORDER },
                        ))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_max_width((inner_w - 28.0).max(180.0));
                            let status_lbl = if activated { "已激活" } else { "未激活" };
                            let status_col = if activated { GREEN_UP } else { RARITY_RARE };
                            match slate_snap.kind {
                                SlateKind::PlutoTrial => {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong("冥王的權柄 · 審判");
                                        ui.colored_label(
                                            status_col,
                                            format!("{} ({}/{})", status_lbl, filled, req),
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new("連線上的石板詞綴效果基底 +40%（可由至高烙印強化），本板自身烙印效果 -30%。")
                                                .small()
                                                .color(TEXT_MUTED),
                                        )
                                        .wrap(),
                                    );
                                }
                                SlateKind::PlutoTaint => {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong("冥王的權柄 · 浸染");
                                        ui.colored_label(
                                            status_col,
                                            format!("{} ({}/{})", status_lbl, filled, req),
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!(
                                                "基底投影比例 12%（-88%，可由至高烙印強化）· 相鄰石板承接烙印天賦（目前相鄰 {} 塊）。",
                                                eval.taint_projected_uids.len()
                                            ))
                                            .small()
                                            .color(TEXT_MUTED),
                                        )
                                        .wrap(),
                                    );
                                }
                                SlateKind::PlutoExile => {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong("冥王的權柄 · 放逐");
                                        ui.colored_label(
                                            status_col,
                                            format!("{} ({}/{})", status_lbl, filled, req),
                                        );
                                    });
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        format!(
                                            "相鄰石板 {}/4 · 不相鄰石板 {}/4（皆須 ≥ 4 才激活權柄）",
                                            eval.exile_counts.0, eval.exile_counts.1
                                        ),
                                    );
                                }
                                _ => {}
                            }
                        });

                    ui.add_space(6.0);
                    ui.strong("選擇變體：");
                    ui.horizontal_wrapped(|ui| match slate_snap.kind {
                        SlateKind::PlutoTrial | SlateKind::PlutoTaint => {
                            for (v, lbl) in [(0u8, "完整神格 (3格)"), (1u8, "殘缺神格 (2格)")] {
                                if ui.selectable_label(slate_snap.variant == v, lbl).clicked() {
                                    if !board.try_transform(
                                        uid,
                                        slate_snap.rotation,
                                        slate_snap.flip_h,
                                        slate_snap.flip_v,
                                        v,
                                    ) {
                                        self.toast_message =
                                            Some("目前位置空間不足，無法切換此變體".to_string());
                                    }
                                }
                            }
                        }
                        SlateKind::PlutoExile => {
                            for (v, lbl) in [(0u8, "左上"), (1, "右上"), (2, "右下"), (3, "左下")]
                            {
                                if ui.selectable_label(slate_snap.variant == v, lbl).clicked() {
                                    let _ = board.try_transform(
                                        uid,
                                        slate_snap.rotation,
                                        slate_snap.flip_h,
                                        slate_snap.flip_v,
                                        v,
                                    );
                                }
                            }
                        }
                        _ => {}
                    });
                    ui.add_space(8.0);
                }

                // 3. Special Adjacency-Copying Slates UI
                let is_copy_slate = matches!(
                    slate_snap.kind,
                    SlateKind::MothFire
                        | SlateKind::PrairieFire
                        | SlateKind::VoidRift
                        | SlateKind::WhereStarsGather
                );
                match slate_snap.kind {
                    SlateKind::MothFire => {
                        ui.strong("複製方向（最後一條非核心天賦）：");
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for &dir in CopyDirection::all_four() {
                                let lbl = format!("{} {}", dir.arrow_zh(), dir.label_zh());
                                if ui
                                    .selectable_label(slate_snap.copy_dir == dir, lbl)
                                    .clicked()
                                {
                                    if let Some(s) = board.get_mut(uid) {
                                        s.copy_dir = dir;
                                    }
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("效果：複製選定方向相鄰石板的最後一條非核心天賦（無法複製核心天賦）。")
                                    .small()
                                    .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    }
                    SlateKind::PrairieFire => {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0_f32, RARITY_LEGENDARY))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.set_max_width((inner_w - 28.0).max(180.0));
                                ui.colored_label(EMBER_GOLD, "固有傳奇效果");
                                ui.add(
                                    egui::Label::new("複製所有正交相鄰石板的最後一條天賦到此石板（無法複製核心天賦）。")
                                        .wrap(),
                                );
                            });
                    }
                    SlateKind::VoidRift => {
                        ui.strong("複製側向（中型或傳奇中型天賦）：");
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for &dir in CopyDirection::all_four() {
                                let lbl = format!("{} {}", dir.arrow_zh(), dir.label_zh());
                                if ui
                                    .selectable_label(slate_snap.copy_dir == dir, lbl)
                                    .clicked()
                                {
                                    if let Some(s) = board.get_mut(uid) {
                                        s.copy_dir = dir;
                                    }
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("效果：複製指定方向所有相鄰石板的中型天賦與傳奇中型天賦。")
                                    .small()
                                    .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    }
                    SlateKind::WhereStarsGather => {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0_f32, RARITY_LEGENDARY))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.set_max_width((inner_w - 28.0).max(180.0));
                                ui.colored_label(EMBER_GOLD, "固有傳奇效果");
                                ui.add(
                                    egui::Label::new("複製全部正交相鄰石板的普通中型天賦（註：無法複製傳奇中型天賦與核心天賦）。")
                                        .wrap(),
                                );
                            });
                    }
                    _ => {}
                }

                // 3.5 Show copied/projected affixes directly on THIS slate (so MothFire / PrairieFire / VoidRift / WhereStarsGather show exactly what they copied & whether it calculates!)
                let copied_entries = eval.copied_entries_for(uid);
                if is_copy_slate || !copied_entries.is_empty() {
                    ui.add_space(8.0);
                    let active_cnt = copied_entries.iter().filter(|e| e.active).count();
                    let inactive_cnt = copied_entries.len().saturating_sub(active_cnt);
                    let header_title = if is_copy_slate {
                        if inactive_cnt > 0 {
                            format!(
                                "🔥 本石板已複製的詞條（{} 條生效 · {} 條未生效）",
                                active_cnt, inactive_cnt
                            )
                        } else {
                            format!("🔥 本石板已複製的詞條（{} 條生效）", active_cnt)
                        }
                    } else {
                        format!("🌑 本石板承接的投影詞條（{} 條）", copied_entries.len())
                    };
                    ui.colored_label(EMBER_GOLD, egui::RichText::new(header_title).strong());
                    ui.add_space(4.0);

                    if copied_entries.is_empty() {
                        let empty_hint = match slate_snap.kind {
                            SlateKind::MothFire | SlateKind::VoidRift => {
                                let (dx, dy) = slate_snap.copy_dir.offset();
                                let mut found_neighbor: Option<String> = None;
                                for (cx, cy) in slate_snap.world_cells() {
                                    if let Some(other_uid) = board.slate_at_cell(cx + dx, cy + dy) {
                                        if other_uid != uid {
                                            if let Some(other) = board.get(other_uid) {
                                                found_neighbor = Some(if other.kind.is_six_god() {
                                                    format!(
                                                        "{}({})",
                                                        other.kind.short_label_zh(),
                                                        other.god.short_zh()
                                                    )
                                                } else {
                                                    other.kind.name_zh().to_string()
                                                });
                                                break;
                                            }
                                        }
                                    }
                                }
                                if let Some(n_name) = found_neighbor {
                                    format!(
                                        "目前【{}】為「{}」，但該石板尚未配置可複製的天賦詞條。",
                                        slate_snap.copy_dir.label_zh(),
                                        n_name
                                    )
                                } else {
                                    format!(
                                        "目前【{}】沒有相鄰石板，請拖曳石板位置或切換複製方向。",
                                        slate_snap.copy_dir.label_zh()
                                    )
                                }
                            }
                            _ => "目前相鄰位置尚未偵測到可複製的天賦詞條，請將本石板移至目標石板正交相鄰格。".to_string(),
                        };
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.set_min_width((inner_w - 28.0).max(180.0));
                                ui.set_max_width((inner_w - 28.0).max(180.0));
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(empty_hint).small().color(TEXT_MUTED),
                                    )
                                    .wrap(),
                                );
                            });
                    } else {
                        for entry in &copied_entries {
                            let (bg, border_col) = if entry.active {
                                (
                                    egui::Color32::from_rgb(20, 30, 42),
                                    ARCANE_CYAN.gamma_multiply(0.75),
                                )
                            } else {
                                (
                                    egui::Color32::from_rgb(44, 24, 18),
                                    EMBER_ORANGE.gamma_multiply(0.8),
                                )
                            };
                            egui::Frame::none()
                                .fill(bg)
                                .stroke(egui::Stroke::new(1.1_f32, border_col))
                                .rounding(egui::Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_min_width((inner_w - 28.0).max(180.0));
                                    ui.set_max_width((inner_w - 28.0).max(180.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(tier_diamond_color(entry.tier), "◆");
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&entry.display_text)
                                                    .color(TEXT_LIGHT),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    ui.add_space(2.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(from) = &entry.copied_from_label {
                                            ui.colored_label(
                                                TEXT_MUTED,
                                                egui::RichText::new(format!("來源：{}", from))
                                                    .small(),
                                            );
                                        }
                                        if entry.active {
                                            match entry.eval_status() {
                                                crate::slates::SlateEvalStatus::ParsedDirectDamage(summary) => {
                                                    ui.colored_label(
                                                        GREEN_UP,
                                                        egui::RichText::new(format!(
                                                            "✔ 已計入 DPS（{}）",
                                                            summary
                                                        ))
                                                        .small()
                                                        .strong(),
                                                    );
                                                }
                                                crate::slates::SlateEvalStatus::HandledBySubsystem(mech) => {
                                                    ui.colored_label(
                                                        ARCANE_CYAN,
                                                        egui::RichText::new(format!(
                                                            "✔ 已計入機制（{}）",
                                                            mech
                                                        ))
                                                        .small(),
                                                    );
                                                }
                                                crate::slates::SlateEvalStatus::BlockedByCondition => {
                                                    ui.colored_label(
                                                        EMBER_GOLD,
                                                        egui::RichText::new("⏸ 條件詞綴（請至右側「條件」頁勾選）")
                                                            .small(),
                                                    );
                                                }
                                                crate::slates::SlateEvalStatus::UnhandledMechanic => {
                                                    ui.colored_label(
                                                        TEXT_MUTED,
                                                        egui::RichText::new("⚠ 未計入計算（純觸發機制／尚無數值公式）")
                                                            .small(),
                                                    );
                                                }
                                            }
                                        } else {
                                            let reason = entry
                                                .inactive_reason
                                                .as_deref()
                                                .unwrap_or("未生效");
                                            ui.colored_label(
                                                RARITY_RARE,
                                                egui::RichText::new(format!("✖ {}", reason))
                                                    .small(),
                                            );
                                        }
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }
                    ui.add_space(4.0);
                }

                // 4. Talent Slots with IN-DROPDOWN Search Box (91TOB searchable combobox!)
                let slot_count = slate_snap.kind.slot_count(slate_snap.variant);
                if slot_count > 0 {
                    for slot_i in 0..slot_count {
                        let (slot_title, options) = allowed_talents_for_slot(
                            slate_snap.kind,
                            slate_snap.god,
                            slate_snap.variant,
                            slot_i,
                        );
                        let current_id =
                            slate_snap.talent_ids.get(slot_i).and_then(|o| o.clone());
                        let current_def = current_id.as_deref().and_then(find_talent);

                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "槽位 #{} · {}（{} 筆）",
                                    slot_i + 1,
                                    slot_title,
                                    options.len()
                                ))
                                .small()
                                .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );

                        let selected_label = if let Some(def) = current_def {
                            format!(
                                "◆ [{}] {}",
                                tier_badge_short(def.tier),
                                truncate_chars(def.text, 24)
                            )
                        } else {
                            "◇ （點擊開啟詞條選擇器 · 支援天賦板與稀有度快篩）".to_string()
                        };
                        let is_picking_this = self.picking_slot == Some((uid, slot_i));
                        let btn_resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new(format!("{}  ▾", selected_label)).color(
                                    current_def
                                        .map(|d| tier_diamond_color(d.tier))
                                        .unwrap_or(TEXT_MUTED),
                                ),
                            )
                            .fill(if is_picking_this {
                                egui::Color32::from_rgb(36, 46, 66)
                            } else {
                                egui::Color32::from_rgb(26, 30, 40)
                            })
                            .stroke(egui::Stroke::new(
                                if is_picking_this { 1.4_f32 } else { 1.0_f32 },
                                if is_picking_this {
                                    EMBER_GOLD
                                } else {
                                    STEEL_BORDER
                                },
                            ))
                            .min_size(egui::vec2(combo_w, 26.0))
                            .truncate(),
                        );
                        if btn_resp.clicked() {
                            if is_picking_this {
                                self.picking_slot = None;
                            } else {
                                self.picking_slot = Some((uid, slot_i));
                                self.picker_tier_filter = None;
                                self.picker_board_filter.clear();
                                self.picker_cat_filter.clear();
                            }
                        }

                        if let Some(def) = current_def {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(def.text).small().color(TEXT_MUTED),
                                )
                                .wrap(),
                            );
                        }
                        ui.add_space(5.0);
                    }
                }

                // 5. Optional Custom Affix Override
                ui.add_space(6.0);
                ui.separator();
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("自訂附加詞條（選填，一行一條，支援限1去重）：")
                            .small()
                            .color(TEXT_MUTED),
                    )
                    .wrap(),
                );
                if let Some(s) = board.get_mut(uid) {
                    ui.add(
                        egui::TextEdit::multiline(&mut s.custom_raw_text)
                            .desired_rows(2)
                            .desired_width(combo_w)
                            .hint_text("例如：額外 +12% 傷害 （神格生效上限：1）"),
                    );
                }
            });

        // 6. 置中大視窗石板詞條挑選器（不再受限於右側底部下拉空間，支援天賦板快選與藍/紫/橙稀有度標籤）
        if let Some((pick_uid, pick_slot)) = self.picking_slot {
            if pick_uid != uid {
                self.picking_slot = None;
            } else {
                let (slot_title, options) = allowed_talents_for_slot(
                    slate_snap.kind,
                    slate_snap.god,
                    slate_snap.variant,
                    pick_slot,
                );
                let current_id = slate_snap.talent_ids.get(pick_slot).and_then(|o| o.clone());
                let search_idx = pick_slot.min(self.slot_searches.len() - 1);
                let screen = ui.ctx().screen_rect();
                let win_w = 780.0_f32.min((screen.width() - 48.0).max(460.0));
                let win_h = 580.0_f32.min((screen.height() - 48.0).max(380.0));
                let mut close_picker = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
                let mut chosen_val: Option<Option<String>> = None;

                // 收集本槽位候選池中的稀有度計數與天賦板清單（維持原始出現順序）
                let all_tiers = [
                    TalentTier::Minor,
                    TalentTier::Medium,
                    TalentTier::LegendaryMedium,
                    TalentTier::Core,
                    TalentTier::PlutoBrand,
                ];
                let mut tier_counts: Vec<(TalentTier, usize)> = Vec::new();
                for t in all_tiers {
                    let cnt = options.iter().filter(|d| d.tier == t).count();
                    if cnt > 0 {
                        tier_counts.push((t, cnt));
                    }
                }
                let mut board_tags: Vec<String> = Vec::new();
                for def in &options {
                    if let Some(tag) = extract_talent_board_tag(def.text) {
                        if !board_tags.iter().any(|b| b == tag) {
                            board_tags.push(tag.to_string());
                        }
                    }
                }

                egui::Window::new(format!(
                    "💎 選擇石板詞條 · 槽位 #{} · {}",
                    pick_slot + 1,
                    slot_title
                ))
                .id(egui::Id::new("slate_affix_picker_modal"))
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(true)
                .default_size([win_w, win_h])
                .min_size([460.0, 360.0])
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .frame(
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(16, 20, 30))
                        .stroke(egui::Stroke::new(1.8_f32, BRONZE_BORDER))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(ui.ctx(), |ui| {
                    // Row 1: 搜尋欄 + 清空此槽 + 關閉
                    ui.horizontal(|ui| {
                        ui.label("🔍 搜尋:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.slot_searches[search_idx])
                                .hint_text("輸入關鍵字（如：魔力、暴擊、額外、抗性、限1）...")
                                .desired_width((ui.available_width() - 210.0).max(200.0)),
                        );
                        if !self.slot_searches[search_idx].is_empty() && ui.small_button("清除").clicked() {
                            self.slot_searches[search_idx].clear();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✖ 關閉").clicked() {
                                close_picker = true;
                            }
                            if ui.button("🗑 清空此槽").clicked() {
                                chosen_val = Some(None);
                                *status_message = format!("已清空槽位 #{}", pick_slot + 1);
                                close_picker = true;
                            }
                        });
                    });

                    // Row 2: 稀有度快篩標籤（藍色魔法 / 紫色稀有 / 橙色傳奇 / 核心 / 冥王烙印）
                    if tier_counts.len() >= 2 {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                            ui.colored_label(TEXT_MUTED, "稀有度:");
                            let all_active = self.picker_tier_filter.is_none();
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(format!("全部 ({})", options.len()))
                                            .size(scaled_size(ui, 12.0))
                                            .color(if all_active { EMBER_GOLD } else { TEXT_LIGHT }),
                                    )
                                    .fill(if all_active {
                                        egui::Color32::from_rgb(48, 40, 26)
                                    } else {
                                        egui::Color32::from_rgb(24, 28, 38)
                                    })
                                    .stroke(egui::Stroke::new(
                                        1.1_f32,
                                        if all_active { EMBER_GOLD } else { STEEL_BORDER },
                                    ))
                                    .rounding(egui::Rounding::same(5.0)),
                                )
                                .clicked()
                            {
                                self.picker_tier_filter = None;
                            }
                            for &(tier, cnt) in &tier_counts {
                                let active = self.picker_tier_filter == Some(tier);
                                let col = tier_diamond_color(tier);
                                let fill = if active {
                                    egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 44)
                                } else {
                                    egui::Color32::from_rgb(24, 28, 38)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(format!(
                                                "◆ {} ({})",
                                                tier_filter_label(tier),
                                                cnt
                                            ))
                                            .size(scaled_size(ui, 12.0))
                                            .color(col),
                                        )
                                        .fill(fill)
                                        .stroke(egui::Stroke::new(
                                            if active { 1.4_f32 } else { 1.0_f32 },
                                            if active { col } else { STEEL_BORDER },
                                        ))
                                        .rounding(egui::Rounding::same(5.0)),
                                    )
                                    .clicked()
                                {
                                    self.picker_tier_filter =
                                        if active { None } else { Some(tier) };
                                }
                            }
                        });
                    }

                    // Row 3: 天賦板快篩標籤（從該槽位候選池的 [天賦板名] 自動提取）
                    if board_tags.len() >= 2 {
                        ui.add_space(5.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                            ui.colored_label(TEXT_MUTED, "天賦板:");
                            let all_b = self.picker_board_filter.is_empty();
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("全部天賦板")
                                            .size(scaled_size(ui, 11.5))
                                            .color(if all_b { EMBER_GOLD } else { TEXT_LIGHT }),
                                    )
                                    .fill(if all_b {
                                        egui::Color32::from_rgb(48, 40, 26)
                                    } else {
                                        egui::Color32::from_rgb(24, 28, 38)
                                    })
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        if all_b { EMBER_GOLD } else { STEEL_BORDER },
                                    ))
                                    .rounding(egui::Rounding::same(5.0)),
                                )
                                .clicked()
                            {
                                self.picker_board_filter.clear();
                            }
                            for tag in &board_tags {
                                let active = self.picker_board_filter == *tag;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(tag)
                                                .size(scaled_size(ui, 11.5))
                                                .color(if active { ARCANE_CYAN } else { TEXT_LIGHT }),
                                        )
                                        .fill(if active {
                                            egui::Color32::from_rgb(22, 46, 62)
                                        } else {
                                            egui::Color32::from_rgb(24, 28, 38)
                                        })
                                        .stroke(egui::Stroke::new(
                                            1.0_f32,
                                            if active { ARCANE_CYAN } else { STEEL_BORDER },
                                        ))
                                        .rounding(egui::Rounding::same(5.0)),
                                    )
                                    .clicked()
                                {
                                    if active {
                                        self.picker_board_filter.clear();
                                    } else {
                                        self.picker_board_filter = tag.clone();
                                    }
                                }
                            }
                        });
                    }

                    // Row 4: 神之譜系 / 冥王石板專屬分類標籤
                    if slate_snap.kind == SlateKind::PedigreeOfGods && pick_slot >= 2 {
                        ui.add_space(5.0);
                        let chips: &[(&str, &str)] = if pick_slot == 2 {
                            &[
                                ("全部", ""),
                                ("額外", "kw:額外"),
                                ("暴擊", "kw:暴擊"),
                                ("護甲", "kw:護甲"),
                                ("抗性", "kw:抗性"),
                                ("祝福", "kw:祝福"),
                                ("魔力", "kw:魔力"),
                                ("召喚", "kw:召喚"),
                            ]
                        } else {
                            &[
                                ("全部", ""),
                                ("巨力", "god:might"),
                                ("狩獵", "god:hunting"),
                                ("知識", "god:knowledge"),
                                ("征戰", "god:war"),
                                ("欺詐", "god:deception"),
                                ("機械", "god:machines"),
                                ("額外", "kw:額外"),
                                ("暴擊", "kw:暴擊"),
                                ("祝福", "kw:祝福"),
                                ("召喚", "kw:召喚"),
                                ("護盾", "kw:護盾"),
                                ("異常", "kw:異常"),
                            ]
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(TEXT_MUTED, "快篩:");
                            for (label, code) in chips {
                                let active = self.picker_cat_filter == *code;
                                if ui.selectable_label(active, *label).clicked() {
                                    self.picker_cat_filter = (*code).to_string();
                                }
                            }
                        });
                    } else if matches!(
                        slate_snap.kind,
                        SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile
                    ) && !(slate_snap.kind == SlateKind::PlutoExile && pick_slot == 0)
                    {
                        ui.add_space(5.0);
                        let is_brand_slot = match slate_snap.kind {
                            SlateKind::PlutoExile => pick_slot >= 4,
                            _ => pick_slot >= 2,
                        };
                        let chips: &[(&str, &str)] = if is_brand_slot {
                            &[
                                ("全部", ""),
                                ("至臻冥王", "pluto:sup"),
                                ("冥王傳奇", "pluto:leg"),
                                ("冥王中/小", "pluto:medmin"),
                                ("六神天賦", "pluto:sixgod"),
                                ("審判", "kw:審判"),
                                ("侵染", "kw:侵染"),
                                ("放逐", "kw:放逐"),
                                ("激進", "kw:激進"),
                                ("詛咒", "kw:詛咒"),
                            ]
                        } else {
                            &[
                                ("全部", ""),
                                ("至臻冥王", "pluto:sup"),
                                ("冥王傳奇", "pluto:leg"),
                                ("冥王中型", "pluto:med"),
                                ("冥王小型", "pluto:min"),
                                ("審判", "kw:審判"),
                                ("侵染", "kw:侵染"),
                                ("放逐", "kw:放逐"),
                                ("激進", "kw:激進"),
                                ("詛咒", "kw:詛咒"),
                            ]
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(TEXT_MUTED, "冥王分類:");
                            for (label, code) in chips {
                                let active = self.picker_cat_filter == *code;
                                if ui.selectable_label(active, *label).clicked() {
                                    self.picker_cat_filter = (*code).to_string();
                                }
                            }
                        });
                    }

                    ui.add_space(4.0);
                    ui.separator();

                    let q = self.slot_searches[search_idx].trim().to_lowercase();
                    let filtered: Vec<_> = options
                        .iter()
                        .filter(|def| {
                            if let Some(tf) = self.picker_tier_filter {
                                if def.tier != tf {
                                    return false;
                                }
                            }
                            if !self.picker_board_filter.is_empty() {
                                if extract_talent_board_tag(def.text)
                                    != Some(self.picker_board_filter.as_str())
                                {
                                    return false;
                                }
                            }
                            if !self.picker_cat_filter.is_empty() {
                                let cat_ok = match self.picker_cat_filter.as_str() {
                                    "pluto:sup" => def.id.starts_with("pluto_brand_"),
                                    "pluto:leg" => def.id.starts_with("pluto_fixed_leg_"),
                                    "pluto:med" => def.id.starts_with("pluto_fixed_med_"),
                                    "pluto:min" => def.id.starts_with("pluto_fixed_min_"),
                                    "pluto:medmin" => {
                                        def.id.starts_with("pluto_fixed_med_")
                                            || def.id.starts_with("pluto_fixed_min_")
                                    }
                                    "pluto:sixgod" => !def.id.starts_with("pluto_"),
                                    "god:might" => def.god == Some(GodKind::Might),
                                    "god:hunting" => def.god == Some(GodKind::Hunting),
                                    "god:knowledge" => def.god == Some(GodKind::Knowledge),
                                    "god:war" => def.god == Some(GodKind::War),
                                    "god:deception" => def.god == Some(GodKind::Deception),
                                    "god:machines" => def.god == Some(GodKind::Machines),
                                    other => {
                                        if let Some(kw) = other.strip_prefix("kw:") {
                                            def.text.contains(kw)
                                        } else {
                                            true
                                        }
                                    }
                                };
                                if !cat_ok {
                                    return false;
                                }
                            }
                            if !q.is_empty() && !def.text.to_lowercase().contains(&q) {
                                return false;
                            }
                            true
                        })
                        .copied()
                        .collect();

                    ui.horizontal(|ui| {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!(
                                "共符合 {} / {} 筆詞條（點擊任一條立即套用，Esc 關閉）",
                                filtered.len(),
                                options.len()
                            ))
                            .small(),
                        );
                    });
                    ui.add_space(4.0);

                    let list_h = (ui.available_height() - 4.0).max(180.0);
                    egui::ScrollArea::vertical()
                        .id_salt(format!("slate_picker_scroll_{}_{}", uid, pick_slot))
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row_w = (ui.available_width() - 8.0).max(240.0);
                            for def in &filtered {
                                let is_cur = current_id.as_deref() == Some(def.id);
                                let col = tier_diamond_color(def.tier);
                                let bg = if is_cur {
                                    egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36)
                                } else {
                                    egui::Color32::from_rgb(22, 26, 36)
                                };
                                let border = if is_cur { col } else { egui::Color32::from_rgb(42, 48, 62) };
                                let resp = egui::Frame::none()
                                    .fill(bg)
                                    .stroke(egui::Stroke::new(if is_cur { 1.4_f32 } else { 1.0_f32 }, border))
                                    .rounding(egui::Rounding::same(5.0))
                                    .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                                    .show(ui, |ui| {
                                        ui.set_width(row_w - 16.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.colored_label(
                                                col,
                                                egui::RichText::new(format!(
                                                    "◆ [{}]",
                                                    tier_badge_short(def.tier)
                                                ))
                                                .size(scaled_size(ui, 12.0))
                                                .strong(),
                                            );
                                            ui.colored_label(
                                                col,
                                                egui::RichText::new(def.text).size(scaled_size(ui, 12.5)),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    chosen_val = Some(Some(def.id.to_string()));
                                    *status_message = format!(
                                        "已設定詞綴：{}",
                                        truncate_chars(def.text, 36)
                                    );
                                    close_picker = true;
                                }
                                ui.add_space(3.0);
                            }
                            if filtered.is_empty() {
                                ui.add_space(16.0);
                                ui.colored_label(
                                    TEXT_MUTED,
                                    "找不到符合目前篩選條件的詞條，請嘗試切換稀有度／天賦板或清除關鍵字。",
                                );
                            }
                        });
                });

                if let Some(next_val) = chosen_val {
                    if let Some(s) = board.get_mut(uid) {
                        s.ensure_slot_len();
                        if let Some(slot_ref) = s.talent_ids.get_mut(pick_slot) {
                            *slot_ref = next_val;
                        }
                    }
                }
                if close_picker {
                    self.picking_slot = None;
                }
            }
        }
    }
}
