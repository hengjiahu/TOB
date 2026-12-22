use crate::slates::{
    allowed_talents_for_slot, evaluate_slate_board, find_talent, is_playable_cell, CopyDirection,
    GodKind, PlacedSlate, SlateBoard, SlateBoardEval, SlateKind, TalentTier, BOARD_SIZE,
};
use crate::ui_widgets::{
    ARCANE_BLUE, ARCANE_CYAN, BG_CANVAS, BG_INNER_CARD, BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD,
    EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY, RARITY_PRECIOUS, RARITY_RARE, RED_DOWN, STEEL_BORDER,
    STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

/// 神格石板編輯器的互動 UI 狀態（不需持久化）
#[derive(Debug, Default)]
pub struct SlateEditorUiState {
    pub selected_uid: Option<u64>,
    pub dragging_uid: Option<u64>,
    pub drag_grab_offset: (i32, i32),
    pub drag_hover_origin: Option<(i32, i32)>,
    pub show_tips_popover: bool,
    pub confirm_clear_all: bool,
    pub talent_search: String,
    pub toast_message: Option<String>,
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

fn placed_slate_palette(slate: &PlacedSlate) -> (egui::Color32, egui::Color32, egui::Color32) {
    // Returns (base_fill, glow_accent, outer_border)
    match slate.kind {
        SlateKind::PlutoTrial | SlateKind::PlutoTaint | SlateKind::PlutoExile => (
            egui::Color32::from_rgb(38, 44, 118),
            egui::Color32::from_rgb(112, 132, 255),
            egui::Color32::from_rgb(156, 172, 255),
        ),
        SlateKind::SixGodZ
        | SlateKind::SixGodL
        | SlateKind::SixGodT
        | SlateKind::SixGodSquare => match slate.god {
            GodKind::Might => (
                egui::Color32::from_rgb(138, 30, 30),
                egui::Color32::from_rgb(235, 76, 52),
                egui::Color32::from_rgb(255, 132, 92),
            ),
            GodKind::Hunting => (
                egui::Color32::from_rgb(24, 108, 72),
                egui::Color32::from_rgb(68, 212, 138),
                egui::Color32::from_rgb(122, 240, 176),
            ),
            GodKind::Knowledge => (
                egui::Color32::from_rgb(28, 70, 146),
                egui::Color32::from_rgb(76, 178, 255),
                egui::Color32::from_rgb(132, 214, 255),
            ),
            GodKind::War => (
                egui::Color32::from_rgb(156, 46, 20),
                egui::Color32::from_rgb(255, 108, 36),
                egui::Color32::from_rgb(255, 162, 84),
            ),
            GodKind::Deception => (
                egui::Color32::from_rgb(92, 34, 134),
                egui::Color32::from_rgb(186, 98, 255),
                egui::Color32::from_rgb(218, 152, 255),
            ),
            GodKind::Machines => (
                egui::Color32::from_rgb(46, 94, 108),
                egui::Color32::from_rgb(218, 182, 82),
                egui::Color32::from_rgb(248, 216, 122),
            ),
        },
        SlateKind::PrairieFire => (
            egui::Color32::from_rgb(158, 52, 88),
            egui::Color32::from_rgb(246, 146, 178),
            egui::Color32::from_rgb(255, 186, 208),
        ),
        SlateKind::MothFire => (
            egui::Color32::from_rgb(152, 82, 18),
            egui::Color32::from_rgb(248, 168, 44),
            egui::Color32::from_rgb(255, 208, 108),
        ),
        SlateKind::FallingStarlight => (
            egui::Color32::from_rgb(142, 86, 46),
            egui::Color32::from_rgb(242, 184, 118),
            egui::Color32::from_rgb(255, 214, 162),
        ),
        _ => (
            egui::Color32::from_rgb(156, 124, 28),
            egui::Color32::from_rgb(250, 214, 72),
            egui::Color32::from_rgb(255, 236, 138),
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
    let pad = 10.0_f32;
    let avail_w = (rect.width() - pad * 2.0).max(16.0);
    let avail_h = (rect.height() - pad * 2.0).max(16.0);
    let cell_sz = (avail_w / max_x as f32).min(avail_h / max_y as f32).clamp(7.0, 18.0);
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
            egui::pos2(origin.x + cx as f32 * cell_sz, origin.y + cy as f32 * cell_sz),
            egui::vec2(cell_sz - 1.0, cell_sz - 1.0),
        );
        painter.rect_filled(r, egui::Rounding::same(1.5), col);
    }
}

/// 繪製星雲感神格石板單格（帶星塵亮點與內層光暈）
fn paint_nebula_cell(
    painter: &egui::Painter,
    rect: egui::Rect,
    base: egui::Color32,
    glow: egui::Color32,
    seed: u64,
    boosted_by_trial: bool,
    projected_by_taint: bool,
) {
    painter.rect_filled(rect, egui::Rounding::same(2.0), base);
    // Soft diagonal nebula glow overlay
    let inner = rect.shrink(rect.width() * 0.14);
    painter.circle_filled(
        egui::pos2(
            inner.left() + inner.width() * (((seed % 5) as f32) * 0.16 + 0.18),
            inner.top() + inner.height() * ((((seed / 7) % 5) as f32) * 0.16 + 0.18),
        ),
        rect.width() * 0.36,
        glow.gamma_multiply(0.42),
    );
    painter.circle_filled(
        egui::pos2(
            inner.right() - inner.width() * ((((seed / 3) % 4) as f32) * 0.15 + 0.15),
            inner.bottom() - inner.height() * ((((seed / 11) % 4) as f32) * 0.15 + 0.15),
        ),
        rect.width() * 0.28,
        glow.gamma_multiply(0.28),
    );
    // Tiny starlight specks
    for i in 0..4u64 {
        let sx = ((seed.wrapping_mul(31).wrapping_add(i * 17)) % 78) as f32 / 100.0 + 0.11;
        let sy = ((seed.wrapping_mul(53).wrapping_add(i * 29)) % 78) as f32 / 100.0 + 0.11;
        painter.circle_filled(
            egui::pos2(rect.left() + rect.width() * sx, rect.top() + rect.height() * sy),
            if i == 0 { 1.5 } else { 1.0 },
            egui::Color32::from_rgba_unmultiplied(255, 250, 232, 165),
        );
    }
    if boosted_by_trial {
        painter.rect_stroke(
            rect.shrink(2.0),
            egui::Rounding::same(2.0),
            egui::Stroke::new(1.5, ARCANE_CYAN),
        );
    } else if projected_by_taint {
        painter.rect_stroke(
            rect.shrink(2.0),
            egui::Rounding::same(2.0),
            egui::Stroke::new(1.5, egui::Color32::from_rgb(164, 122, 255)),
        );
    }
}

/// 繪製 6×6 八角形石板縮圖預覽（用於石板契靈頁總覽卡片）
pub fn paint_mini_board_preview(ui: &mut egui::Ui, board: &SlateBoard, cell_sz: f32) -> egui::Response {
    let gap = 2.0_f32;
    let side = cell_sz * BOARD_SIZE as f32 + gap * (BOARD_SIZE as f32 - 1.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect.expand(4.0), egui::Rounding::same(6.0), egui::Color32::from_rgb(7, 9, 13));

    for y in 0..BOARD_SIZE as i32 {
        for x in 0..BOARD_SIZE as i32 {
            let cell_rect = egui::Rect::from_min_size(
                egui::pos2(
                    rect.left() + x as f32 * (cell_sz + gap),
                    rect.top() + y as f32 * (cell_sz + gap),
                ),
                egui::vec2(cell_sz, cell_sz),
            );
            if !is_playable_cell(x, y) {
                painter.rect_filled(cell_rect, egui::Rounding::same(1.0), egui::Color32::from_rgb(5, 6, 9));
            } else {
                painter.rect_filled(
                    cell_rect,
                    egui::Rounding::same(2.0),
                    egui::Color32::from_rgb(46, 56, 74),
                );
            }
        }
    }

    for s in &board.slates {
        let (base, glow, border) = placed_slate_palette(s);
        for (x, y) in s.world_cells() {
            let cell_rect = egui::Rect::from_min_size(
                egui::pos2(
                    rect.left() + x as f32 * (cell_sz + gap),
                    rect.top() + y as f32 * (cell_sz + gap),
                ),
                egui::vec2(cell_sz, cell_sz),
            );
            paint_nebula_cell(
                painter,
                cell_rect,
                base,
                glow,
                s.uid.wrapping_mul(13) ^ (x as u64 * 7 + y as u64 * 19),
                false,
                false,
            );
            painter.rect_stroke(
                cell_rect,
                egui::Rounding::same(2.0),
                egui::Stroke::new(1.0, border.gamma_multiply(0.65)),
            );
        }
    }

    resp
}

impl SlateEditorUiState {
    /// 渲染完整 91TOB 風格三欄式神格石板編輯器（可直接嵌入主頁或浮動彈窗）
    /// 回傳 `true` 若使用者點擊「保存 / 關閉」按鈕。
    pub fn show_full_editor(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        status_message: &mut String,
        show_close_button: bool,
    ) -> bool {
        let mut request_close = false;
        let eval = evaluate_slate_board(board);

        // Ensure selected_uid still exists
        if let Some(uid) = self.selected_uid {
            if board.get(uid).is_none() {
                self.selected_uid = None;
            }
        }

        // ==================== TOP HEADER BAR (Matches 91TOB) ====================
        ui.horizontal(|ui| {
            ui.colored_label(
                EMBER_GOLD,
                egui::RichText::new("🪨 神格石板編輯器（91TOB 6×6 棋盤規格）")
                    .size(16.0)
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
                        "已保存神格石板配置：{} 塊石板，{} 條生效詞條。",
                        board.slates.len(),
                        eval.active_entries.len()
                    );
                    request_close = true;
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
                if ui.button("⬆ 匯入石板").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                    {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            if let Ok(loaded) = serde_json::from_str::<SlateBoard>(&content) {
                                *board = loaded;
                                self.selected_uid = None;
                                *status_message = format!("已匯入石板配置：{}", path.display());
                            } else {
                                self.toast_message = Some("匯入失敗：JSON 格式不符合神格石板結構".to_string());
                            }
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
        });

        if self.show_tips_popover {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(24, 34, 52))
                .stroke(egui::Stroke::new(1.2, ARCANE_CYAN))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            ARCANE_CYAN,
                            "💡 小技巧：先擺邊上的大型石板（如眾星歸所、神之譜系），最後再擺長條（寰空神隙）與 1×1 蛾火，更不容易卡住！支援直接拖曳石板移動，點擊空白格返回總覽。",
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
                .stroke(egui::Stroke::new(1.2, RED_DOWN))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(RARITY_RARE, format!("⚠ {}", toast));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✖").clicked() {
                                self.toast_message = None;
                            }
                        });
                    });
                });
        }

        ui.separator();

        // ==================== 3-COLUMN 91TOB LAYOUT ====================
        let total_w = ui.available_width();
        let total_h = ui.available_height().max(520.0);
        let left_w = 246.0_f32.min(total_w * 0.24);
        let right_w = 340.0_f32.min(total_w * 0.34).max(280.0);
        let center_w = (total_w - left_w - right_w - 20.0).max(340.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            // ---------------- LEFT COLUMN: 石板庫 (14 Slate Shapes) ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    egui::Frame::none()
                        .fill(BG_INNER_CARD)
                        .stroke(egui::Stroke::new(1.0, STEEL_DARK))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.strong(egui::RichText::new("石板庫").size(14.5).color(TEXT_LIGHT));
                            ui.colored_label(
                                TEXT_MUTED,
                                egui::RichText::new("點擊選擇並自動置入棋盤（共 14 種）").size(11.0),
                            );
                            ui.add_space(6.0);

                            egui::ScrollArea::vertical()
                                .id_salt("slate_library_scroll")
                                .max_height((total_h - 68.0).max(360.0))
                                .show(ui, |ui| {
                                    let card_w = ((left_w - 30.0) / 2.0).max(86.0);
                                    let card_h = 92.0_f32;
                                    egui::Grid::new("slate_library_2col")
                                        .spacing([8.0, 8.0])
                                        .show(ui, |ui| {
                                            for (idx, &kind) in SlateKind::all().iter().enumerate() {
                                                let disabled = board.can_add_kind(kind).is_err();
                                                let count = board.count_kind(kind);
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(card_w, card_h),
                                                    egui::Sense::click(),
                                                );
                                                let hovered = resp.hovered() && !disabled;
                                                ui.painter().rect(
                                                    rect,
                                                    egui::Rounding::same(8.0),
                                                    if disabled {
                                                        egui::Color32::from_rgb(12, 15, 22)
                                                    } else if hovered {
                                                        egui::Color32::from_rgb(28, 36, 52)
                                                    } else {
                                                        BG_PANEL_DARK
                                                    },
                                                    egui::Stroke::new(
                                                        if hovered { 1.8 } else { 1.0 },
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
                                                    egui::pos2(rect.right(), rect.bottom() - 20.0),
                                                );
                                                paint_mini_shape(ui.painter(), icon_rect, kind, disabled);

                                                ui.painter().text(
                                                    egui::pos2(rect.center().x, rect.bottom() - 10.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    kind.short_label_zh(),
                                                    egui::FontId::proportional(10.5),
                                                    if disabled { TEXT_MUTED } else { TEXT_LIGHT },
                                                );

                                                if count > 0 {
                                                    let badge_text = match kind.max_count() {
                                                        Some(lim) => format!("{}/{}", count, lim),
                                                        None => format!("×{}", count),
                                                    };
                                                    ui.painter().text(
                                                        egui::pos2(rect.right() - 5.0, rect.top() + 9.0),
                                                        egui::Align2::RIGHT_CENTER,
                                                        badge_text,
                                                        egui::FontId::proportional(9.5),
                                                        if disabled { RED_DOWN } else { EMBER_GOLD },
                                                    );
                                                }

                                                let tip = if disabled {
                                                    format!("{}（已達置入上限或冥王互斥）", kind.name_zh())
                                                } else {
                                                    format!("點擊置入：{}", kind.name_zh())
                                                };
                                                if resp.on_hover_text(tip).clicked() {
                                                    match board.try_add_slate(kind) {
                                                        Ok(uid) => {
                                                            self.selected_uid = Some(uid);
                                                            self.toast_message = None;
                                                            *status_message = format!("已置入神格石板：{}", kind.name_zh());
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

            // ---------------- CENTER COLUMN: 6×6 Octagonal Board + Action Bar ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(center_w, total_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_min_width(center_w);
                    ui.set_max_width(center_w);
                    self.show_center_board(ui, board, &eval, center_w, total_h, status_message);
                },
            );

            // ---------------- RIGHT COLUMN: Overview / Selected Slate Editor ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, total_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    egui::Frame::none()
                        .fill(BG_INNER_CARD)
                        .stroke(egui::Stroke::new(1.0, STEEL_DARK))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_min_height((total_h - 22.0).max(460.0));
                            if let Some(uid) = self.selected_uid {
                                self.show_right_slate_editor(ui, board, &eval, uid, status_message);
                            } else {
                                self.show_right_overview(ui, board, &eval, status_message);
                            }
                        });
                },
            );
        });

        request_close
    }

    fn show_center_board(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        center_w: f32,
        total_h: f32,
        status_message: &mut String,
    ) {
        let gap = 2.0_f32;
        let max_board_side = (center_w - 24.0).min(total_h - 110.0).clamp(300.0, 478.0);
        let cell_sz = ((max_board_side - gap * (BOARD_SIZE as f32 - 1.0)) / BOARD_SIZE as f32).floor();
        let board_px = cell_sz * BOARD_SIZE as f32 + gap * (BOARD_SIZE as f32 - 1.0);

        // Board container
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(6, 8, 12))
            .stroke(egui::Stroke::new(1.4, BRONZE_BORDER.gamma_multiply(0.7)))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                let (board_rect, resp) = ui.allocate_exact_size(
                    egui::vec2(board_px, board_px),
                    egui::Sense::click_and_drag(),
                );
                let painter = ui.painter();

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
                    if (0..BOARD_SIZE as i32).contains(&cx) && (0..BOARD_SIZE as i32).contains(&cy) {
                        Some((cx, cy))
                    } else {
                        None
                    }
                };

                // 1. Paint 6×6 background cells (24 slate-700 playable + 12 pure black corners)
                for y in 0..BOARD_SIZE as i32 {
                    for x in 0..BOARD_SIZE as i32 {
                        let r = cell_rect_at(x, y);
                        if !is_playable_cell(x, y) {
                            painter.rect_filled(r, egui::Rounding::same(1.0), egui::Color32::from_rgb(4, 5, 8));
                        } else {
                            let is_trial_line = eval.trial_line_cells.contains(&(x, y));
                            let fill = if is_trial_line {
                                egui::Color32::from_rgb(44, 62, 92)
                            } else {
                                egui::Color32::from_rgb(51, 65, 85) // Tailwind bg-slate-700
                            };
                            painter.rect_filled(r, egui::Rounding::same(3.0), fill);
                            if is_trial_line {
                                painter.rect_stroke(
                                    r.shrink(1.0),
                                    egui::Rounding::same(3.0),
                                    egui::Stroke::new(1.0, ARCANE_CYAN.gamma_multiply(0.55)),
                                );
                            }
                        }
                    }
                }

                // 2. Paint placed slates (skip currently dragged slate's old ghost; render it semi-transparent)
                for s in &board.slates {
                    let is_selected = self.selected_uid == Some(s.uid);
                    let is_dragging = self.dragging_uid == Some(s.uid);
                    let (mut base, mut glow, border) = placed_slate_palette(s);
                    if is_dragging {
                        base = base.gamma_multiply(0.35);
                        glow = glow.gamma_multiply(0.35);
                    }
                    let boosted = eval.trial_boosted_uids.contains(&s.uid);
                    let projected = eval.taint_projected_uids.contains(&s.uid);
                    let cells = s.world_cells();

                    for &(cx, cy) in &cells {
                        let r = cell_rect_at(cx, cy);
                        paint_nebula_cell(
                            painter,
                            r,
                            base,
                            glow,
                            s.uid.wrapping_mul(37) ^ (cx as u64 * 13 + cy as u64 * 29),
                            boosted,
                            projected,
                        );

                        // Draw outer contour edges only where neighbor is NOT part of this slate
                        let stroke = egui::Stroke::new(
                            if is_selected { 2.6 } else { 1.4 },
                            if is_selected { egui::Color32::WHITE } else { border },
                        );
                        if !cells.contains(&(cx, cy - 1)) {
                            painter.line_segment([r.left_top(), r.right_top()], stroke);
                        }
                        if !cells.contains(&(cx, cy + 1)) {
                            painter.line_segment([r.left_bottom(), r.right_bottom()], stroke);
                        }
                        if !cells.contains(&(cx - 1, cy)) {
                            painter.line_segment([r.left_top(), r.left_bottom()], stroke);
                        }
                        if !cells.contains(&(cx + 1, cy)) {
                            painter.line_segment([r.right_top(), r.right_bottom()], stroke);
                        }
                    }

                    // Label on the first cell of the slate
                    if let Some(&(fx, fy)) = cells.first() {
                        let r = cell_rect_at(fx, fy);
                        let badge = if s.kind.is_six_god() {
                            s.god.short_zh().to_string()
                        } else {
                            s.kind.short_label_zh().to_string()
                        };
                        painter.text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            badge,
                            egui::FontId::proportional((cell_sz * 0.21).clamp(10.0, 14.0)),
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, if is_dragging { 90 } else { 225 }),
                        );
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

                    // Render live drag ghost preview (green = valid, red = blocked)
                    if let (Some(slate), Some((nx, ny))) = (board.get(drag_uid), self.drag_hover_origin) {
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
                        for &(px, py) in &preview_cells {
                            if (0..BOARD_SIZE as i32).contains(&px) && (0..BOARD_SIZE as i32).contains(&py) {
                                let r = cell_rect_at(px, py);
                                painter.rect(
                                    r,
                                    egui::Rounding::same(3.0),
                                    fill,
                                    egui::Stroke::new(2.0, stroke_col),
                                );
                            }
                        }
                    }

                    if resp.drag_stopped() {
                        if let Some((nx, ny)) = self.drag_hover_origin {
                            if !board.try_move_to(drag_uid, nx, ny) {
                                self.toast_message = Some("目標位置超出邊界或與其他石板重疊，已自動復位".to_string());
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
                                self.selected_uid = Some(uid);
                                self.talent_search.clear();
                            } else if is_playable_cell(cx, cy) {
                                // Click empty playable cell -> deselect & return to Overview
                                self.selected_uid = None;
                            }
                        }
                    }
                }
            });

        ui.add_space(10.0);

        // ==================== BOTTOM ACTION TOOLBAR (91TOB Style) ====================
        if let Some(uid) = self.selected_uid {
            if let Some(slate) = board.get(uid).cloned() {
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(1.0, STEEL_BORDER))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("⬆").on_hover_text("向上移動 1 格").clicked() {
                                let _ = board.try_move(uid, 0, -1);
                            }
                            if ui.button("⬇").on_hover_text("向下移動 1 格").clicked() {
                                let _ = board.try_move(uid, 0, 1);
                            }
                            if ui.button("⬅").on_hover_text("向左移動 1 格").clicked() {
                                let _ = board.try_move(uid, -1, 0);
                            }
                            if ui.button("➡").on_hover_text("向右移動 1 格").clicked() {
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
                                    self.toast_message = Some("周圍空間不足，無法旋轉此石板".to_string());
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
                                    self.toast_message = Some("周圍空間不足，無法水平翻轉此石板".to_string());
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
                                    self.toast_message = Some("周圍空間不足，無法垂直翻轉此石板".to_string());
                                }
                            }

                            ui.separator();

                            let rm_btn = egui::Button::new(
                                egui::RichText::new("🗑 移除").color(egui::Color32::WHITE).strong(),
                            )
                            .fill(egui::Color32::from_rgb(152, 38, 42));
                            if ui.add(rm_btn).clicked() {
                                board.remove(uid);
                                self.selected_uid = None;
                                *status_message = format!("已從棋盤移除：{}", slate.kind.name_zh());
                            }
                        });
                    });
            }
        } else {
            ui.colored_label(
                TEXT_MUTED,
                "點擊左側石板庫置入石板 · 拖曳棋盤石板調整位置 · 點擊石板編輯天賦詞綴",
            );
        }
    }

    /// 右欄模式 A：總覽面板（已生效 / 未生效 / 已置入石板 + 生效/未生效詞條列表 + 清空）
    fn show_right_overview(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        status_message: &mut String,
    ) {
        ui.strong(egui::RichText::new("總覽").size(15.0).color(TEXT_LIGHT));
        ui.add_space(6.0);

        // 3-column summary stats header
        egui::Frame::none()
            .fill(BG_PANEL_DARK)
            .stroke(egui::Stroke::new(1.0, STEEL_DARK))
            .rounding(egui::Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(8.0, 8.0))
            .show(ui, |ui| {
                ui.columns(3, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.colored_label(
                            GREEN_UP,
                            egui::RichText::new(format!("{}", eval.active_entries.len()))
                                .size(19.0)
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("已生效").size(11.0));
                    });
                    cols[1].vertical_centered(|ui| {
                        ui.colored_label(
                            if eval.inactive_entries.is_empty() {
                                TEXT_LIGHT
                            } else {
                                EMBER_ORANGE
                            },
                            egui::RichText::new(format!("{}", eval.inactive_entries.len()))
                                .size(19.0)
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("未生效").size(11.0));
                    });
                    cols[2].vertical_centered(|ui| {
                        ui.colored_label(
                            ARCANE_CYAN,
                            egui::RichText::new(format!("{}", board.slates.len()))
                                .size(19.0)
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, egui::RichText::new("已置入石板").size(11.0));
                    });
                });
            });

        ui.add_space(8.0);

        let list_h = (ui.available_height() - 48.0).max(200.0);
        egui::ScrollArea::vertical()
            .id_salt("slate_overview_scroll")
            .max_height(list_h)
            .show(ui, |ui| {
                ui.strong(format!("生效詞條 ({})", eval.active_entries.len()));
                ui.add_space(4.0);
                if eval.active_entries.is_empty() {
                    ui.colored_label(TEXT_MUTED, "（尚未配置任何天賦詞條，點擊棋盤石板開始打造）");
                } else {
                    for entry in &eval.active_entries {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0, STEEL_DARK))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(tier_diamond_color(entry.tier), "◆");
                                    ui.label(egui::RichText::new(&entry.display_text).size(12.0).color(TEXT_LIGHT));
                                });
                            });
                        ui.add_space(3.0);
                    }
                }

                if !eval.inactive_entries.is_empty() {
                    ui.add_space(10.0);
                    ui.colored_label(
                        EMBER_ORANGE,
                        egui::RichText::new(format!("未生效詞條 ({})", eval.inactive_entries.len())).strong(),
                    );
                    ui.add_space(4.0);
                    for entry in &eval.inactive_entries {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(44, 24, 18))
                            .stroke(egui::Stroke::new(1.2, EMBER_ORANGE.gamma_multiply(0.75)))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(tier_diamond_color(entry.tier), "◆");
                                    ui.label(egui::RichText::new(&entry.display_text).size(12.0).color(TEXT_LIGHT));
                                });
                                if let Some(reason) = &entry.inactive_reason {
                                    ui.colored_label(
                                        RARITY_RARE,
                                        egui::RichText::new(format!("  ↳ {} ({})", reason, entry.source_label))
                                            .size(10.5),
                                    );
                                }
                            });
                        ui.add_space(3.0);
                    }
                }
            });

        ui.add_space(8.0);

        // Bottom Clear All button with confirmation guard
        if self.confirm_clear_all {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(56, 20, 22))
                .stroke(egui::Stroke::new(1.2, RED_DOWN))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.colored_label(TEXT_LIGHT, "確認要清空棋盤上所有神格石板與詞綴？");
                    ui.horizontal(|ui| {
                        if ui.button("✔ 確認清空").clicked() {
                            board.slates.clear();
                            self.selected_uid = None;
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
            .stroke(egui::Stroke::new(1.0, RED_DOWN.gamma_multiply(0.5)))
            .min_size(egui::vec2(ui.available_width(), 32.0));
            if ui.add_enabled(!board.slates.is_empty(), clear_btn).clicked() {
                if board.has_any_configured_affixes() {
                    self.confirm_clear_all = true;
                } else {
                    board.slates.clear();
                    self.selected_uid = None;
                }
            }
        }
    }

    /// 右欄模式 B：單塊石板打造與詞綴編輯面板
    fn show_right_slate_editor(
        &mut self,
        ui: &mut egui::Ui,
        board: &mut SlateBoard,
        eval: &SlateBoardEval,
        uid: u64,
        status_message: &mut String,
    ) {
        let Some(slate_snap) = board.get(uid).cloned() else {
            self.selected_uid = None;
            return;
        };

        ui.horizontal(|ui| {
            ui.colored_label(
                EMBER_GOLD,
                egui::RichText::new(slate_snap.kind.name_zh()).size(14.5).strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("← 返回總覽").clicked() {
                    self.selected_uid = None;
                }
            });
        });

        if eval.trial_boosted_uids.contains(&uid) {
            ui.colored_label(ARCANE_CYAN, "⚡ 受到「冥王：審判」連線增幅：詞綴效果 +70%");
        }
        if eval.taint_projected_uids.contains(&uid) {
            ui.colored_label(
                egui::Color32::from_rgb(178, 138, 255),
                "🌑 受到「冥王：浸染」投影：承接 20% 烙印天賦",
            );
        }
        ui.separator();

        let scroll_h = (ui.available_height() - 8.0).max(320.0);
        egui::ScrollArea::vertical()
            .id_salt("slate_editor_right_scroll")
            .max_height(scroll_h)
            .show(ui, |ui| {
                // 1. Six Gods selector (for normal Six God slates)
                if slate_snap.kind.is_six_god() {
                    ui.strong("選擇六神神系：");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for &g in GodKind::all() {
                            let active = slate_snap.god == g;
                            let btn = egui::Button::new(
                                egui::RichText::new(g.label_zh())
                                    .size(11.5)
                                    .color(if active { egui::Color32::WHITE } else { TEXT_LIGHT }),
                            )
                            .fill(if active {
                                egui::Color32::from_rgb(76, 38, 24)
                            } else {
                                BG_PANEL_DARK
                            })
                            .stroke(egui::Stroke::new(
                                1.2,
                                if active { EMBER_ORANGE } else { STEEL_BORDER },
                            ));
                            if ui.add(btn).clicked() {
                                if let Some(s) = board.get_mut(uid) {
                                    s.god = g;
                                }
                            }
                        }
                    });
                    ui.add_space(8.0);
                }

                // 2. Pluto Divinity status card + variant selector
                if slate_snap.kind.is_pluto() {
                    let (filled, req) = slate_snap.pluto_brand_progress();
                    let activated = filled >= req && req > 0;
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(24, 28, 56))
                        .stroke(egui::Stroke::new(
                            1.3,
                            if activated { ARCANE_CYAN } else { STEEL_BORDER },
                        ))
                        .rounding(egui::Rounding::same(6.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let status_lbl = if activated { "已激活" } else { "未激活" };
                            let status_col = if activated { GREEN_UP } else { RARITY_RARE };
                            match slate_snap.kind {
                                SlateKind::PlutoTrial => {
                                    ui.horizontal(|ui| {
                                        ui.strong("冥王的權柄 · 審判");
                                        ui.colored_label(status_col, format!("{} ({}/{})", status_lbl, filled, req));
                                    });
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        "冥王神格之間連線上（正交直線）的石板，其詞綴效果提升 +70%。",
                                    );
                                }
                                SlateKind::PlutoTaint => {
                                    ui.horizontal(|ui| {
                                        ui.strong("冥王的權柄 · 浸染");
                                        ui.colored_label(status_col, format!("{} ({}/{})", status_lbl, filled, req));
                                    });
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        format!(
                                            "基礎投影比例 20% · 正交相鄰石板承接烙印天賦（目前相鄰 {} 塊）。",
                                            eval.taint_projected_uids.len()
                                        ),
                                    );
                                }
                                SlateKind::PlutoExile => {
                                    ui.horizontal(|ui| {
                                        ui.strong("冥王的權柄 · 放逐");
                                        ui.colored_label(status_col, format!("{} ({}/{})", status_lbl, filled, req));
                                    });
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        format!(
                                            "相鄰石板 {}/4 · 不相鄰石板 {}/4",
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
                                        self.toast_message = Some("目前位置空間不足，無法切換此變體".to_string());
                                    }
                                }
                            }
                        }
                        SlateKind::PlutoExile => {
                            for (v, lbl) in [(0u8, "左上"), (1, "右上"), (2, "右下"), (3, "左下")] {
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
                match slate_snap.kind {
                    SlateKind::MothFire => {
                        ui.strong("複製方向（最後一條非核心天賦）：");
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for &dir in CopyDirection::all_four() {
                                if ui
                                    .selectable_label(slate_snap.copy_dir == dir, dir.label_zh())
                                    .clicked()
                                {
                                    if let Some(s) = board.get_mut(uid) {
                                        s.copy_dir = dir;
                                    }
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.colored_label(
                            TEXT_MUTED,
                            "效果：複製選定方向相鄰石板的最後一條非核心天賦（無法複製核心天賦）。",
                        );
                    }
                    SlateKind::PrairieFire => {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0, RARITY_LEGENDARY))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.colored_label(EMBER_GOLD, "固有傳奇效果");
                                ui.label("複製所有正交相鄰石板的最後一條天賦到此石板（無法複製核心天賦）。");
                            });
                    }
                    SlateKind::VoidRift => {
                        ui.strong("複製側向（中型或傳奇中型天賦）：");
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for &dir in CopyDirection::all_four() {
                                if ui
                                    .selectable_label(slate_snap.copy_dir == dir, dir.label_zh())
                                    .clicked()
                                {
                                    if let Some(s) = board.get_mut(uid) {
                                        s.copy_dir = dir;
                                    }
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.colored_label(
                            TEXT_MUTED,
                            "效果：複製指定方向所有相鄰石板的中型天賦與傳奇中型天賦。",
                        );
                    }
                    SlateKind::WhereStarsGather => {
                        egui::Frame::none()
                            .fill(BG_PANEL_DARK)
                            .stroke(egui::Stroke::new(1.0, RARITY_LEGENDARY))
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.colored_label(EMBER_GOLD, "固有傳奇效果");
                                ui.label("複製全部正交相鄰石板的普通中型天賦（註：無法複製傳奇中型天賦與核心天賦）。");
                            });
                    }
                    _ => {}
                }

                // 4. Talent Slot Searchable Dropdowns
                let slot_count = slate_snap.kind.slot_count(slate_snap.variant);
                if slot_count > 0 {
                    ui.horizontal(|ui| {
                        ui.label("🔍 篩選詞綴:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.talent_search)
                                .hint_text("輸入關鍵字如：額外、暴擊、穿透、新神...")
                                .desired_width(180.0),
                        );
                        if !self.talent_search.is_empty() && ui.small_button("清除").clicked() {
                            self.talent_search.clear();
                        }
                    });
                    ui.add_space(6.0);

                    let q = self.talent_search.trim().to_lowercase();
                    for slot_i in 0..slot_count {
                        let (slot_title, options) = allowed_talents_for_slot(
                            slate_snap.kind,
                            slate_snap.god,
                            slate_snap.variant,
                            slot_i,
                        );
                        let current_id = slate_snap
                            .talent_ids
                            .get(slot_i)
                            .and_then(|o| o.clone());
                        let current_def = current_id.as_deref().and_then(find_talent);

                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!("槽位 #{} · {}", slot_i + 1, slot_title)).size(11.0),
                        );

                        let selected_label = if let Some(def) = current_def {
                            format!("◆ {}", def.text)
                        } else {
                            "◇ （空置）".to_string()
                        };

                        let mut next_val = current_id.clone();
                        egui::ComboBox::from_id_salt(format!("slate_{}_slot_{}", uid, slot_i))
                            .width(ui.available_width() - 8.0)
                            .selected_text(
                                egui::RichText::new(selected_label).color(
                                    current_def
                                        .map(|d| tier_diamond_color(d.tier))
                                        .unwrap_or(TEXT_MUTED),
                                ),
                            )
                            .show_ui(ui, |ui| {
                                if ui.selectable_value(&mut next_val, None, "◇ （空置）").clicked() {
                                    *status_message = format!("已清空槽位 #{}", slot_i + 1);
                                }
                                for def in options {
                                    if !q.is_empty() && !def.text.to_lowercase().contains(&q) {
                                        continue;
                                    }
                                    let opt_val = Some(def.id.to_string());
                                    let text = egui::RichText::new(format!("◆ {}", def.text))
                                        .color(tier_diamond_color(def.tier));
                                    if ui.selectable_value(&mut next_val, opt_val, text).clicked() {
                                        *status_message = format!("已設定詞綴：{}", def.text);
                                    }
                                }
                            });

                        if next_val != current_id {
                            if let Some(s) = board.get_mut(uid) {
                                s.ensure_slot_len();
                                if let Some(slot_ref) = s.talent_ids.get_mut(slot_i) {
                                    *slot_ref = next_val;
                                }
                            }
                        }
                        ui.add_space(5.0);
                    }
                }

                // 5. Optional Custom / OCR Affix Override (compatible with any season roll!)
                ui.add_space(6.0);
                ui.separator();
                ui.colored_label(
                    TEXT_MUTED,
                    egui::RichText::new("自訂 / OCR 附加詞條（選填，一行一條，直接參與 DPS 結算）：").size(11.0),
                );
                if let Some(s) = board.get_mut(uid) {
                    ui.add(
                        egui::TextEdit::multiline(&mut s.custom_raw_text)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text("例如：額外 +12% 傷害"),
                    );
                }
            });
    }
}

/// 繪製石板契靈頁的精簡石板摘要卡（左側 6×6 棋盤縮圖 + 右側統計與「打開神格石板編輯器」按鈕）
pub fn show_slate_summary_card(
    ui: &mut egui::Ui,
    board: &SlateBoard,
    on_open_editor: &mut bool,
) {
    let eval = evaluate_slate_board(board);
    ui.horizontal_top(|ui| {
        if paint_mini_board_preview(ui, board, 30.0)
            .on_hover_text("點擊開啟 91TOB 規格 6×6 神格石板編輯器")
            .clicked()
        {
            *on_open_editor = true;
        }
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.colored_label(
                    EMBER_GOLD,
                    egui::RichText::new("🪨 神格石板盤面（6×6 八角棋盤 · 24 格）")
                        .size(15.0)
                        .strong(),
                );
                ui.add_space(8.0);
                let open_btn = egui::Button::new(
                    egui::RichText::new("🧩 打開神格石板編輯器")
                        .color(egui::Color32::WHITE)
                        .strong(),
                )
                .fill(ARCANE_BLUE);
                if ui.add(open_btn).clicked() {
                    *on_open_editor = true;
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.colored_label(ARCANE_CYAN, format!("已置入石板：{} 塊", board.slates.len()));
                ui.separator();
                ui.colored_label(GREEN_UP, format!("生效詞條：{} 條", eval.active_entries.len()));
                ui.separator();
                ui.colored_label(
                    if eval.inactive_entries.is_empty() {
                        TEXT_MUTED
                    } else {
                        EMBER_ORANGE
                    },
                    format!("未生效詞條：{} 條", eval.inactive_entries.len()),
                );
            });
            ui.add_space(6.0);
            if eval.active_entries.is_empty() {
                ui.colored_label(
                    TEXT_MUTED,
                    "尚未置入或設定石板詞條。支援 14 種 91TOB 石板（含冥王審判/浸染/放逐、六神石板、神之譜系、神性一角、星星蛾火、蛾火燎原、寰空神隙、眾星歸所）與即時相鄰複製結算。",
                );
            } else {
                for entry in eval.active_entries.iter().take(6) {
                    ui.horizontal(|ui| {
                        ui.colored_label(tier_diamond_color(entry.tier), "◆");
                        ui.label(egui::RichText::new(&entry.display_text).size(12.0).color(TEXT_LIGHT));
                    });
                }
                if eval.active_entries.len() > 6 {
                    ui.colored_label(
                        TEXT_MUTED,
                        format!("... 以及另外 {} 條生效詞條（點擊編輯器查看全部）", eval.active_entries.len() - 6),
                    );
                }
            }
        });
    });
}
