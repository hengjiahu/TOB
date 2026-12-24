use crate::assets::IconCache;
use crate::models::{SupportCategory, SupportGem};
use eframe::egui;

// Style C Steampunk-Arcane Gunmetal & Bronze Palette
pub const BG_CANVAS: egui::Color32 = egui::Color32::from_rgb(13, 17, 24);
pub const BG_PANEL_DARK: egui::Color32 = egui::Color32::from_rgb(20, 26, 36);
pub const BG_INNER_CARD: egui::Color32 = egui::Color32::from_rgb(16, 21, 30);
pub const BG_RAIL: egui::Color32 = egui::Color32::from_rgb(11, 14, 20);

pub const BRONZE_BORDER: egui::Color32 = egui::Color32::from_rgb(132, 92, 62);
pub const BRONZE_DARK: egui::Color32 = egui::Color32::from_rgb(64, 45, 34);
pub const STEEL_BORDER: egui::Color32 = egui::Color32::from_rgb(66, 86, 108);
pub const STEEL_DARK: egui::Color32 = egui::Color32::from_rgb(35, 46, 62);

pub const EMBER_ORANGE: egui::Color32 = egui::Color32::from_rgb(255, 118, 48);
pub const EMBER_GOLD: egui::Color32 = egui::Color32::from_rgb(255, 186, 73);
pub const ARCANE_CYAN: egui::Color32 = egui::Color32::from_rgb(48, 213, 255);
pub const ARCANE_BLUE: egui::Color32 = egui::Color32::from_rgb(56, 152, 236);
pub const RARITY_LEGENDARY: egui::Color32 = egui::Color32::from_rgb(255, 140, 42);
pub const RARITY_PRECIOUS: egui::Color32 = egui::Color32::from_rgb(178, 96, 255);
pub const RARITY_RARE: egui::Color32 = egui::Color32::from_rgb(232, 188, 66);
pub const GREEN_UP: egui::Color32 = egui::Color32::from_rgb(72, 224, 138);
pub const RED_DOWN: egui::Color32 = egui::Color32::from_rgb(245, 92, 92);
pub const TEXT_LIGHT: egui::Color32 = egui::Color32::from_rgb(232, 238, 248);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(138, 154, 178);

const FONT_SCALE_DATA_KEY: &str = "tli_global_font_scale";

/// 寫入全域字體縮放倍率至 egui::Context，供所有主頁與彈窗元件統一讀取
pub fn set_ctx_font_scale(ctx: &egui::Context, scale: f32) {
    let s = scale.clamp(0.85, 1.40);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(FONT_SCALE_DATA_KEY), s));
}

/// 讀取全域字體縮放倍率
pub fn ctx_font_scale(ctx: &egui::Context) -> f32 {
    ctx.data(|d| {
        d.get_temp::<f32>(egui::Id::new(FONT_SCALE_DATA_KEY))
            .unwrap_or(1.0)
    })
}

/// 讀取當前 UI 所屬 Context 的全域字體縮放倍率
pub fn ui_font_scale(ui: &egui::Ui) -> f32 {
    ctx_font_scale(ui.ctx())
}

/// 依全域字體倍率計算實際字號（供 RichText::size 統一使用）
pub fn scaled_size(ui: &egui::Ui, base: f32) -> f32 {
    (base * ui_font_scale(ui)).clamp(8.0, 36.0)
}

/// 依全域字體倍率建立等比例字型（供 painter.text / layout_no_wrap 統一使用）
pub fn scaled_font(ui: &egui::Ui, base: f32) -> egui::FontId {
    egui::FontId::proportional(scaled_size(ui, base))
}

fn chamfered_polygon(rect: egui::Rect, cut: f32) -> Vec<egui::Pos2> {
    vec![
        egui::pos2(rect.left() + cut, rect.top()),
        egui::pos2(rect.right() - cut, rect.top()),
        egui::pos2(rect.right(), rect.top() + cut),
        egui::pos2(rect.right(), rect.bottom() - cut),
        egui::pos2(rect.right() - cut, rect.bottom()),
        egui::pos2(rect.left() + cut, rect.bottom()),
        egui::pos2(rect.left(), rect.bottom() - cut),
        egui::pos2(rect.left(), rect.top() + cut),
    ]
}

/// 繪製 Style C 金屬斜角外框 + 雙層內框 + 四角鉚釘
pub fn paint_beveled_frame(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: egui::Color32,
    outer_border: egui::Color32,
    inner_border: egui::Color32,
    cut: f32,
    rivets: bool,
) {
    // Outer chamfered shell
    painter.add(egui::Shape::convex_polygon(
        chamfered_polygon(rect, cut),
        fill,
        egui::Stroke::new(2.0_f32, outer_border),
    ));

    // Inner recessed bevel
    let inner = rect.shrink(4.0);
    if inner.width() > 20.0 && inner.height() > 20.0 {
        painter.add(egui::Shape::convex_polygon(
            chamfered_polygon(inner, (cut - 2.0).max(2.0)),
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(1.0_f32, inner_border),
        ));
    }

    // Subtle top metallic sheen line
    painter.line_segment(
        [
            egui::pos2(rect.left() + cut + 4.0, rect.top() + 1.5),
            egui::pos2(rect.right() - cut - 4.0, rect.top() + 1.5),
        ],
        egui::Stroke::new(1.0_f32, outer_border.gamma_multiply(0.55)),
    );

    // 4 Corner Rivets
    if rivets && rect.width() > 60.0 && rect.height() > 40.0 {
        let off = cut * 0.72 + 4.0;
        let corners = [
            egui::pos2(rect.left() + off, rect.top() + off),
            egui::pos2(rect.right() - off, rect.top() + off),
            egui::pos2(rect.left() + off, rect.bottom() - off),
            egui::pos2(rect.right() - off, rect.bottom() - off),
        ];
        for c in corners {
            painter.circle_filled(c, 2.6, outer_border);
            painter.circle_filled(egui::pos2(c.x - 0.6, c.y - 0.6), 1.0, TEXT_LIGHT.gamma_multiply(0.5));
        }
    }
}

/// 繪製帶金屬斜角外框的容器面板（背景嚴格繪製於子元件下方）
pub fn beveled_panel(
    ui: &mut egui::Ui,
    outer_border: egui::Color32,
    inner_border: egui::Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner_idx = ui.painter().add(egui::Shape::Noop);
    let sheen_idx = ui.painter().add(egui::Shape::Noop);
    let rivet_indices = [
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
    ];

    let resp = egui::Frame::none()
        .outer_margin(egui::Margin {
            left: 2.0,
            right: 12.0,
            top: 2.0,
            bottom: 2.0,
        })
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });

    let rect = resp.response.rect;
    let cut = 10.0_f32;
    ui.painter().set(
        bg_idx,
        egui::Shape::convex_polygon(
            chamfered_polygon(rect, cut),
            BG_PANEL_DARK,
            egui::Stroke::new(2.0_f32, outer_border),
        ),
    );
    let inner = rect.shrink(4.0);
    if inner.width() > 20.0 && inner.height() > 20.0 {
        ui.painter().set(
            inner_idx,
            egui::Shape::convex_polygon(
                chamfered_polygon(inner, 8.0),
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0_f32, inner_border),
            ),
        );
    }
    ui.painter().set(
        sheen_idx,
        egui::Shape::line_segment(
            [
                egui::pos2(rect.left() + cut + 4.0, rect.top() + 1.5),
                egui::pos2(rect.right() - cut - 4.0, rect.top() + 1.5),
            ],
            egui::Stroke::new(1.0_f32, outer_border.gamma_multiply(0.55)),
        ),
    );
    let off = cut * 0.72 + 4.0;
    let corners = [
        egui::pos2(rect.left() + off, rect.top() + off),
        egui::pos2(rect.right() - off, rect.top() + off),
        egui::pos2(rect.left() + off, rect.bottom() - off),
        egui::pos2(rect.right() - off, rect.bottom() - off),
    ];
    for (idx, c) in rivet_indices.into_iter().zip(corners.into_iter()) {
        ui.painter()
            .set(idx, egui::Shape::circle_filled(c, 2.5, outer_border));
    }
}

/// 繪製統一 Style C 鍛造古銅金標題面板（深槍鐵斜角底板 + 古銅金雙層框 + 四角鉚釘 + 置中雕花標題橫幅）
pub fn titled_bronze_panel(
    ui: &mut egui::Ui,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner_idx = ui.painter().add(egui::Shape::Noop);
    let sheen_idx = ui.painter().add(egui::Shape::Noop);
    let rivet_indices = [
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
    ];
    let rivet_hi_indices = [
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
        ui.painter().add(egui::Shape::Noop),
    ];

    let resp = egui::Frame::none()
        .outer_margin(egui::Margin {
            left: 2.0,
            right: 12.0,
            top: 2.0,
            bottom: 2.0,
        })
        .inner_margin(egui::Margin {
            left: 14.0,
            right: 14.0,
            top: 8.0,
            bottom: 14.0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Top centered title header bar inside the bronze panel
            let hdr_w = ui.available_width().max(80.0);
            let (hdr_rect, _) = ui.allocate_exact_size(egui::vec2(hdr_w, 26.0), egui::Sense::hover());
            let strip = hdr_rect.shrink2(egui::vec2(4.0, 0.0));
            if strip.width() > 24.0 {
                // Multi-segment horizontal bronze gradient strip (darker at wings, warm burnished bronze at center)
                let steps = 15;
                let seg_w = strip.width() / (steps as f32);
                let wing_col = egui::Color32::from_rgb(24, 24, 32);
                let core_col = egui::Color32::from_rgb(62, 43, 31);
                for i in 0..steps {
                    let norm = ((i as f32) + 0.5) / (steps as f32);
                    let center_weight = 1.0 - (norm * 2.0 - 1.0).abs();
                    let col = lerp_color(wing_col, core_col, center_weight.powf(0.8));
                    let x0 = strip.left() + (i as f32) * seg_w;
                    let seg = egui::Rect::from_min_max(
                        egui::pos2(x0, strip.top()),
                        egui::pos2((x0 + seg_w + 0.6).min(strip.right()), strip.bottom()),
                    );
                    ui.painter().rect_filled(seg, egui::Rounding::same(3.0), col);
                }

                // Subtle top & bottom bronze trim lines on the header strip
                ui.painter().line_segment(
                    [
                        egui::pos2(strip.left() + 8.0, strip.top() + 0.5),
                        egui::pos2(strip.right() - 8.0, strip.top() + 0.5),
                    ],
                    egui::Stroke::new(1.0_f32, BRONZE_BORDER.gamma_multiply(0.38)),
                );
                ui.painter().line_segment(
                    [
                        egui::pos2(strip.left() + 4.0, strip.bottom() - 0.5),
                        egui::pos2(strip.right() - 4.0, strip.bottom() - 0.5),
                    ],
                    egui::Stroke::new(1.2_f32, BRONZE_BORDER.gamma_multiply(0.72)),
                );

                // Measure bold gold-white title text
                let title_col = lerp_color(EMBER_GOLD, TEXT_LIGHT, 0.48);
                let title_font = scaled_font(ui, 13.5);
                let galley = ui.painter().layout_no_wrap(
                    title.to_string(),
                    title_font.clone(),
                    title_col,
                );
                let half_tw = galley.size().x * 0.5;
                let cy = strip.center().y;
                let cx = strip.center().x;

                // Ornamental flanking lines & diamond studs
                let ornament_gap = 10.0_f32;
                let left_diamond_x = cx - half_tw - ornament_gap;
                let right_diamond_x = cx + half_tw + ornament_gap;
                let wing_pad = 14.0_f32;

                if left_diamond_x > strip.left() + wing_pad + 8.0 {
                    ui.painter().line_segment(
                        [
                            egui::pos2(strip.left() + wing_pad, cy),
                            egui::pos2(left_diamond_x - 5.0, cy),
                        ],
                        egui::Stroke::new(1.1_f32, BRONZE_BORDER.gamma_multiply(0.75)),
                    );
                }
                if right_diamond_x + 5.0 < strip.right() - wing_pad - 8.0 {
                    ui.painter().line_segment(
                        [
                            egui::pos2(right_diamond_x + 5.0, cy),
                            egui::pos2(strip.right() - wing_pad, cy),
                        ],
                        egui::Stroke::new(1.1_f32, BRONZE_BORDER.gamma_multiply(0.75)),
                    );
                }

                for dx in [left_diamond_x, right_diamond_x] {
                    if dx > strip.left() + 6.0 && dx < strip.right() - 6.0 {
                        let d_pts = vec![
                            egui::pos2(dx, cy - 3.0),
                            egui::pos2(dx + 3.0, cy),
                            egui::pos2(dx, cy + 3.0),
                            egui::pos2(dx - 3.0, cy),
                        ];
                        ui.painter().add(egui::Shape::convex_polygon(
                            d_pts,
                            EMBER_GOLD.gamma_multiply(0.88),
                            egui::Stroke::NONE,
                        ));
                    }
                }

                // Paint bold gold-white title text (with subtle dark drop shadow for crisp contrast)
                let text_pos = egui::pos2(cx - half_tw, cy - galley.size().y * 0.5);
                ui.painter().text(
                    egui::pos2(cx + 0.8, cy + 0.8),
                    egui::Align2::CENTER_CENTER,
                    title,
                    title_font,
                    egui::Color32::from_black_alpha(150),
                );
                ui.painter().galley(text_pos, galley, title_col);
            }

            ui.add_space(6.0);
            add_contents(ui);
        });

    let rect = resp.response.rect;
    let cut = 10.0_f32;
    ui.painter().set(
        bg_idx,
        egui::Shape::convex_polygon(
            chamfered_polygon(rect, cut),
            BG_PANEL_DARK,
            egui::Stroke::new(2.0_f32, BRONZE_BORDER),
        ),
    );
    let inner = rect.shrink(4.0);
    if inner.width() > 20.0 && inner.height() > 20.0 {
        ui.painter().set(
            inner_idx,
            egui::Shape::convex_polygon(
                chamfered_polygon(inner, 8.0),
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0_f32, BRONZE_DARK),
            ),
        );
    }
    ui.painter().set(
        sheen_idx,
        egui::Shape::line_segment(
            [
                egui::pos2(rect.left() + cut + 4.0, rect.top() + 1.5),
                egui::pos2(rect.right() - cut - 4.0, rect.top() + 1.5),
            ],
            egui::Stroke::new(1.0_f32, BRONZE_BORDER.gamma_multiply(0.58)),
        ),
    );
    let off = cut * 0.72 + 4.0;
    let corners = [
        egui::pos2(rect.left() + off, rect.top() + off),
        egui::pos2(rect.right() - off, rect.top() + off),
        egui::pos2(rect.left() + off, rect.bottom() - off),
        egui::pos2(rect.right() - off, rect.bottom() - off),
    ];
    for ((idx, hi_idx), c) in rivet_indices
        .into_iter()
        .zip(rivet_hi_indices.into_iter())
        .zip(corners.into_iter())
    {
        ui.painter()
            .set(idx, egui::Shape::circle_filled(c, 2.6, BRONZE_BORDER));
        ui.painter().set(
            hi_idx,
            egui::Shape::circle_filled(
                egui::pos2(c.x - 0.6, c.y - 0.6),
                1.0,
                TEXT_LIGHT.gamma_multiply(0.5),
            ),
        );
    }
}

/// 繪製英雄追憶三槽專屬金屬圓環與奧術核心徽章
/// - `slot_idx == 0` (Lv.45 本源): 熾焰漩渦寶珠
/// - `slot_idx == 1` (Lv.60 守己): 寒晶奧術菱鑽
/// - `slot_idx == 2` (Lv.75 奮進): 璀璨耀金星芒
pub fn paint_memory_emblem(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    slot_idx: usize,
    active: bool,
) {
    let (primary_raw, hi_raw) = match slot_idx {
        0 => (EMBER_ORANGE, EMBER_GOLD),
        1 => (ARCANE_CYAN, egui::Color32::from_rgb(195, 246, 255)),
        _ => (EMBER_GOLD, egui::Color32::from_rgb(255, 244, 198)),
    };
    let primary = if active {
        primary_raw
    } else {
        primary_raw.gamma_multiply(0.38)
    };
    let hi = if active {
        hi_raw
    } else {
        hi_raw.gamma_multiply(0.38)
    };
    let ring_border = if active { BRONZE_BORDER } else { STEEL_BORDER };

    // 1. Ambient outer glow
    if active {
        painter.circle_filled(center, radius * 1.14, primary.gamma_multiply(0.16));
    }

    // 2. Recessed dark medallion disc + ornate metallic bezel
    painter.circle(
        center,
        radius * 0.96,
        BG_CANVAS,
        egui::Stroke::new(2.0_f32, ring_border),
    );
    painter.circle_stroke(
        center,
        radius * 0.78,
        egui::Stroke::new(1.1_f32, primary.gamma_multiply(if active { 0.70 } else { 0.30 })),
    );

    // 8 metallic watchwork bezel studs
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let pt = egui::pos2(
            center.x + radius * 0.88 * a.cos(),
            center.y + radius * 0.88 * a.sin(),
        );
        painter.circle_filled(
            pt,
            (radius * 0.065).clamp(1.0, 1.9),
            if active {
                lerp_color(BRONZE_BORDER, EMBER_GOLD, 0.35)
            } else {
                STEEL_DARK
            },
        );
    }

    // 3. Slot-specific arcane core emblem
    match slot_idx {
        0 => {
            // Lv.45 本源: Fiery ember swirl & blazing core orb
            painter.circle_filled(center, radius * 0.56, primary.gamma_multiply(0.24));
            for arm in 0..3 {
                let base_a = (arm as f32) * std::f32::consts::TAU / 3.0 - 0.35;
                let pts: Vec<egui::Pos2> = (0..6)
                    .map(|step| {
                        let t = (step as f32) / 5.0;
                        let r = radius * (0.64 - 0.38 * t);
                        let a = base_a + t * 1.35;
                        egui::pos2(center.x + r * a.cos(), center.y + r * a.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new((radius * 0.11).clamp(1.4, 2.5), primary),
                ));
            }
            painter.circle_filled(center, radius * 0.31, primary);
            painter.circle_filled(center, radius * 0.18, hi);
            painter.circle_filled(
                egui::pos2(center.x - radius * 0.05, center.y - radius * 0.05),
                (radius * 0.07).max(1.0),
                TEXT_LIGHT,
            );
        }
        1 => {
            // Lv.60 守己: Icy arcane crystal diamond + ward facets
            painter.circle_filled(center, radius * 0.54, primary.gamma_multiply(0.22));
            let ward_r = radius * 0.45;
            let ward_sq = vec![
                egui::pos2(center.x - ward_r, center.y - ward_r),
                egui::pos2(center.x + ward_r, center.y - ward_r),
                egui::pos2(center.x + ward_r, center.y + ward_r),
                egui::pos2(center.x - ward_r, center.y + ward_r),
            ];
            painter.add(egui::Shape::convex_polygon(
                ward_sq,
                ARCANE_BLUE.gamma_multiply(if active { 0.16 } else { 0.06 }),
                egui::Stroke::new(1.0_f32, ARCANE_BLUE.gamma_multiply(if active { 0.72 } else { 0.30 })),
            ));

            let outer_diamond = vec![
                egui::pos2(center.x, center.y - radius * 0.64),
                egui::pos2(center.x + radius * 0.42, center.y),
                egui::pos2(center.x, center.y + radius * 0.64),
                egui::pos2(center.x - radius * 0.42, center.y),
            ];
            painter.add(egui::Shape::convex_polygon(
                outer_diamond,
                primary.gamma_multiply(0.36),
                egui::Stroke::new(1.7_f32, primary),
            ));

            let inner_diamond = vec![
                egui::pos2(center.x, center.y - radius * 0.34),
                egui::pos2(center.x + radius * 0.20, center.y),
                egui::pos2(center.x, center.y + radius * 0.34),
                egui::pos2(center.x - radius * 0.20, center.y),
            ];
            painter.add(egui::Shape::convex_polygon(
                inner_diamond,
                hi.gamma_multiply(0.88),
                egui::Stroke::NONE,
            ));
        }
        _ => {
            // Lv.75 奮進: Golden radiant 8-point starburst
            painter.circle_filled(center, radius * 0.56, primary.gamma_multiply(0.24));
            for ray in 0..8 {
                let a = (ray as f32) * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
                let tip_r = if ray % 2 == 0 {
                    radius * 0.66
                } else {
                    radius * 0.48
                };
                let side_r = radius * 0.16;
                let perp = a + std::f32::consts::FRAC_PI_2;
                let ray_poly = vec![
                    center,
                    egui::pos2(center.x + side_r * perp.cos(), center.y + side_r * perp.sin()),
                    egui::pos2(center.x + tip_r * a.cos(), center.y + tip_r * a.sin()),
                    egui::pos2(center.x - side_r * perp.cos(), center.y - side_r * perp.sin()),
                ];
                painter.add(egui::Shape::convex_polygon(
                    ray_poly,
                    primary.gamma_multiply(if ray % 2 == 0 { 0.85 } else { 0.58 }),
                    egui::Stroke::new(0.9_f32, hi.gamma_multiply(0.75)),
                ));
            }
            painter.circle_filled(center, radius * 0.22, primary);
            painter.circle_filled(center, radius * 0.12, hi);
        }
    }
}

/// 繪製 Style C 漸層發光條（支援生命、護盾、邊際收益長條）
pub fn paint_gradient_bar(
    ui: &mut egui::Ui,
    frac: f32,
    c_start: egui::Color32,
    c_end: egui::Color32,
    height: f32,
) {
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::Rounding::same(height * 0.5),
        egui::Color32::from_rgb(12, 16, 24),
        egui::Stroke::new(1.0_f32, STEEL_DARK),
    );

    let clamped = frac.clamp(0.0, 1.0);
    let fill_w = (rect.width() - 2.0) * clamped;
    if fill_w > 2.0 {
        let steps = 16;
        let seg_w = fill_w / (steps as f32);
        for i in 0..steps {
            let t = (i as f32) / ((steps - 1) as f32);
            let col = lerp_color(c_start, c_end, t);
            let x0 = rect.left() + 1.0 + (i as f32) * seg_w;
            let seg = egui::Rect::from_min_max(
                egui::pos2(x0, rect.top() + 1.0),
                egui::pos2((x0 + seg_w + 0.6).min(rect.left() + 1.0 + fill_w), rect.bottom() - 1.0),
            );
            ui.painter().rect_filled(seg, egui::Rounding::same(height * 0.35), col);
        }
    }
}

/// 繪製 Style C 分段發光抗性條（20 格獨立發光刻度）
pub fn paint_segmented_res_bar(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    value_pct: f64,
    cap_pct: f64,
    color: egui::Color32,
) {
    ui.horizontal(|ui| {
        ui.colored_label(color, egui::RichText::new(icon).size(scaled_size(ui, 13.0)));
        ui.label(
            egui::RichText::new(label)
                .size(scaled_size(ui, 12.5))
                .color(TEXT_LIGHT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status = if value_pct >= cap_pct {
                format!("{:.0}% (MAX)", value_pct)
            } else {
                format!("{:.0}%", value_pct)
            };
            ui.colored_label(
                if value_pct >= cap_pct { color } else { TEXT_LIGHT },
                egui::RichText::new(status).size(scaled_size(ui, 12.0)).strong(),
            );
        });
    });

    let width = ui.available_width().max(60.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 9.0), egui::Sense::hover());
    let segments = 20;
    let gap = 2.0_f32;
    let seg_w = ((rect.width() - gap * ((segments - 1) as f32)) / (segments as f32)).max(2.0);
    let lit_count = (((value_pct / cap_pct).clamp(0.0, 1.0)) * (segments as f64)).round() as usize;

    for i in 0..segments {
        let x0 = rect.left() + (i as f32) * (seg_w + gap);
        let seg = egui::Rect::from_min_size(egui::pos2(x0, rect.top() + 1.0), egui::vec2(seg_w, 7.0));
        let col = if i < lit_count {
            let t = (i as f32) / (segments as f32);
            lerp_color(color.gamma_multiply(0.75), color, t)
        } else {
            egui::Color32::from_rgb(26, 33, 46)
        };
        ui.painter().rect_filled(seg, egui::Rounding::same(1.5), col);
    }
}

pub fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8 };
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// 等比例填滿裁切（CSS object-fit: cover），避免頭像在長方形卡片內被拉扁或壓縮。
/// `vertical_bias`: 0.0 靠上對齊（保留頭部/臉部）、0.5 置中、1.0 靠下。
pub fn paint_image_cover(
    ui: &egui::Ui,
    tex: &egui::TextureHandle,
    rect: egui::Rect,
    rounding: f32,
    vertical_bias: f32,
) {
    let [tw, th] = tex.size();
    if tw == 0 || th == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tex_aspect = (tw as f32) / (th as f32);
    let rect_aspect = rect.width() / rect.height();

    let uv = if rect_aspect > tex_aspect {
        // Container is wider than texture -> crop top/bottom
        let vis_h = (tex_aspect / rect_aspect).clamp(0.05, 1.0);
        let y0 = (1.0 - vis_h) * vertical_bias.clamp(0.0, 1.0);
        egui::Rect::from_min_max(egui::pos2(0.0, y0), egui::pos2(1.0, y0 + vis_h))
    } else {
        // Container is taller than texture -> crop left/right symmetrically
        let vis_w = (rect_aspect / tex_aspect).clamp(0.05, 1.0);
        let x0 = (1.0 - vis_w) * 0.5;
        egui::Rect::from_min_max(egui::pos2(x0, 0.0), egui::pos2(x0 + vis_w, 1.0))
    };

    egui::Image::new(tex)
        .uv(uv)
        .rounding(egui::Rounding::same(rounding))
        .paint_at(ui, rect);
}

/// 等比例完整置中縮放（CSS object-fit: contain），避免長條裝備圖示在正方形格子內被拉寬變形。
pub fn paint_image_contain(
    ui: &egui::Ui,
    tex: &egui::TextureHandle,
    rect: egui::Rect,
    rounding: f32,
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

    egui::Image::new(tex)
        .rounding(egui::Rounding::same(rounding))
        .paint_at(ui, fitted);
}

fn hex_points(center: egui::Pos2, radius: f32) -> Vec<egui::Pos2> {
    (0..6)
        .map(|i| {
            let angle = std::f32::consts::FRAC_PI_3 * (i as f32) - std::f32::consts::FRAC_PI_2;
            egui::pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin())
        })
        .collect()
}

/// 繪製遊戲風格六角技能槽（用於左側直排主動/被動技能欄與中央核心槽）
#[allow(dead_code)]
#[allow(clippy::too_many_arguments)]
pub fn paint_skill_hex_slot(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    url: &str,
    fallback: &str,
    radius: f32,
    border_col: egui::Color32,
    selected: bool,
    badge_text: Option<&str>,
) -> egui::Response {
    let size = egui::vec2(radius * 2.25, radius * 2.25);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let center = rect.center();
    let hovered = response.hovered();
    let active_col = if selected {
        border_col
    } else if hovered {
        lerp_color(border_col, TEXT_LIGHT, 0.25)
    } else {
        border_col.gamma_multiply(0.75)
    };

    // 1. Soft outer arcane/ember glow when selected or hovered
    if selected || hovered {
        ui.painter().add(egui::Shape::convex_polygon(
            hex_points(center, radius * 1.09),
            border_col.gamma_multiply(if selected { 0.28 } else { 0.15 }),
            egui::Stroke::NONE,
        ));
    }

    // 2. Dark hexagon body
    ui.painter().add(egui::Shape::convex_polygon(
        hex_points(center, radius * 0.97),
        BG_INNER_CARD,
        egui::Stroke::new(if selected { 2.4_f32 } else { 1.6_f32 }, active_col),
    ));

    // 3. Skill icon fitted inside hexagon or fallback label
    let img_rect = egui::Rect::from_center_size(center, egui::vec2(radius * 1.26, radius * 1.26));
    if !url.is_empty() {
        if let Some(tex) = cache.get_or_request(ui.ctx(), url) {
            paint_image_cover(ui, tex, img_rect, radius * 0.28, 0.5);
        } else {
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                fallback,
                egui::FontId::proportional((radius * 0.34).clamp(10.0, 14.0)),
                TEXT_LIGHT,
            );
        }
    } else {
        let is_plus = fallback.trim() == "+";
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            fallback,
            egui::FontId::proportional(if is_plus {
                (radius * 0.62).clamp(14.0, 22.0)
            } else {
                (radius * 0.34).clamp(10.0, 14.0)
            }),
            if is_plus {
                if hovered { ARCANE_CYAN } else { TEXT_MUTED }
            } else {
                TEXT_LIGHT
            },
        );
    }

    // 4. Crisp inner bevel + outer border overlay so icon never bleeds over frame
    ui.painter().add(egui::Shape::convex_polygon(
        hex_points(center, radius * 0.87),
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(1.0_f32, active_col.gamma_multiply(if selected { 0.45 } else { 0.22 })),
    ));
    ui.painter().add(egui::Shape::convex_polygon(
        hex_points(center, radius * 0.97),
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(if selected { 2.4_f32 } else { 1.6_f32 }, active_col),
    ));

    // 5. Optional tiny keybind badge at bottom-right corner
    if let Some(badge) = badge_text.filter(|b| !b.is_empty()) {
        let badge_pos = egui::pos2(center.x + radius * 0.66, center.y + radius * 0.62);
        let badge_r = (radius * 0.30).clamp(8.5, 11.5);
        ui.painter().circle(
            badge_pos,
            badge_r,
            if selected {
                egui::Color32::from_rgb(24, 34, 48)
            } else {
                BG_CANVAS
            },
            egui::Stroke::new(1.3_f32, active_col),
        );
        ui.painter().text(
            badge_pos,
            egui::Align2::CENTER_CENTER,
            badge,
            egui::FontId::proportional((badge_r * 1.05).clamp(8.5, 11.0)),
            if selected { border_col } else { TEXT_LIGHT },
        );
    }

    response
}

/// 繪製 5 連星盤六角輔助技能槽（內嵌真實 TLIDB 輔助圖示 + 華貴/崇高/觸媒膠囊徽章 + 下方名稱與 +XX% 倍率）
pub fn paint_support_hex_slot(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    gem: Option<&SupportGem>,
    radius: f32,
    slot_idx: usize,
) -> (egui::Response, egui::Pos2) {
    let gem_colors = [
        ARCANE_CYAN,
        ARCANE_BLUE,
        EMBER_ORANGE,
        RARITY_PRECIOUS,
        EMBER_GOLD,
    ];
    let badge_spec = gem.and_then(|g| match g.category {
        SupportCategory::Noble => Some((
            egui::Color32::from_rgb(0x4A, 0x20, 0x78),
            RARITY_PRECIOUS,
            "★ 華貴",
        )),
        SupportCategory::Sublime => Some((
            egui::Color32::from_rgb(0x5A, 0x40, 0x14),
            EMBER_GOLD,
            "★ 崇高",
        )),
        SupportCategory::ActivationMedium => Some((
            egui::Color32::from_rgb(0x14, 0x46, 0x5A),
            ARCANE_CYAN,
            "◆ 觸媒",
        )),
        SupportCategory::NormalActive | SupportCategory::PassiveOnly => None,
    });
    let gem_col = if let Some((_, accent, _)) = badge_spec {
        accent
    } else {
        gem_colors[slot_idx % gem_colors.len()]
    };
    let active = gem.is_some();

    let width = (radius * 2.45).max(82.0);
    let height = radius * 2.15 + 34.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let hex_center = egui::pos2(rect.center().x, rect.top() + radius * 1.08);
    let hovered = resp.hovered();

    let border_col = if active {
        gem_col
    } else if hovered {
        ARCANE_CYAN
    } else {
        STEEL_BORDER
    };

    if active || hovered {
        ui.painter().add(egui::Shape::convex_polygon(
            hex_points(hex_center, radius * 1.10),
            border_col.gamma_multiply(if hovered { 0.30 } else { 0.16 }),
            egui::Stroke::NONE,
        ));
    }

    ui.painter().add(egui::Shape::convex_polygon(
        hex_points(hex_center, radius * 0.96),
        BG_INNER_CARD,
        egui::Stroke::new(if active || hovered { 2.1_f32 } else { 1.3_f32 }, border_col),
    ));

    if let Some(g) = gem {
        let more_label = if g.more_pct.abs() < 0.05 {
            format!("Lv.{}", g.level)
        } else if (g.more_pct - g.more_pct.round()).abs() < 0.05 {
            if g.more_pct > 0.0 {
                format!("Lv.{} · +{:.0}%", g.level, g.more_pct)
            } else {
                format!("Lv.{} · {:.0}%", g.level, g.more_pct)
            }
        } else if g.more_pct > 0.0 {
            format!("Lv.{} · +{:.1}%", g.level, g.more_pct)
        } else {
            format!("Lv.{} · {:.1}%", g.level, g.more_pct)
        };
        let img_rect =
            egui::Rect::from_center_size(hex_center, egui::vec2(radius * 1.26, radius * 1.26));
        if !g.icon_url.is_empty() {
            if let Some(tex) = cache.get_or_request(ui.ctx(), &g.icon_url) {
                paint_image_cover(ui, tex, img_rect, radius * 0.26, 0.5);
            } else {
                ui.painter().text(
                    hex_center,
                    egui::Align2::CENTER_CENTER,
                    &more_label,
                    scaled_font(ui, 11.0),
                    TEXT_LIGHT,
                );
            }
        } else {
            ui.painter().text(
                hex_center,
                egui::Align2::CENTER_CENTER,
                &more_label,
                scaled_font(ui, 11.0),
                TEXT_LIGHT,
            );
        }

        // Crisp border overlay
        ui.painter().add(egui::Shape::convex_polygon(
            hex_points(hex_center, radius * 0.96),
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(if hovered { 2.3_f32 } else { 2.0_f32 }, border_col),
        ));

        // Optional glowing category pill badge right at the bottom edge of the hexagon
        let name_y = if let Some((pill_fill, pill_border, pill_text)) = badge_spec {
            let pill_center = egui::pos2(rect.center().x, hex_center.y + radius * 0.86);
            let glow_rect = egui::Rect::from_center_size(pill_center, egui::vec2(48.0, 17.0));
            ui.painter().rect_filled(
                glow_rect,
                egui::Rounding::same(8.5),
                pill_border.gamma_multiply(if hovered { 0.34 } else { 0.22 }),
            );
            let pill_rect = egui::Rect::from_center_size(pill_center, egui::vec2(44.0, 14.0));
            ui.painter().rect(
                pill_rect,
                egui::Rounding::same(7.0),
                pill_fill,
                egui::Stroke::new(1.2_f32, pill_border),
            );
            ui.painter().text(
                pill_center,
                egui::Align2::CENTER_CENTER,
                pill_text,
                egui::FontId::proportional(9.5),
                TEXT_LIGHT,
            );
            hex_center.y + radius + 13.5
        } else {
            hex_center.y + radius + 9.5
        };

        // Support name + More % cleanly underneath
        ui.painter().text(
            egui::pos2(rect.center().x, name_y),
            egui::Align2::CENTER_CENTER,
            &g.name,
            egui::FontId::proportional((10.5 * ui_font_scale(ui)).clamp(9.0, 14.0)),
            if hovered { TEXT_LIGHT } else { TEXT_LIGHT.gamma_multiply(0.92) },
        );
        ui.painter().text(
            egui::pos2(rect.center().x, name_y + (12.0 * ui_font_scale(ui)).clamp(11.0, 16.0)),
            egui::Align2::CENTER_CENTER,
            &more_label,
            egui::FontId::proportional((10.0 * ui_font_scale(ui)).clamp(8.5, 13.5)),
            gem_col,
        );
    } else {
        let (empty_label, empty_col) = match slot_idx {
            0 => ("① 觸媒/輔助", ARCANE_CYAN.gamma_multiply(0.85)),
            1 => ("② 輔助槽", TEXT_MUTED.gamma_multiply(0.75)),
            2 => ("③ 華貴/輔助", RARITY_PRECIOUS.gamma_multiply(0.88)),
            3 => ("④ 輔助槽", TEXT_MUTED.gamma_multiply(0.75)),
            4 => ("⑤ 崇高/輔助", EMBER_GOLD.gamma_multiply(0.88)),
            _ => ("空輔助槽", TEXT_MUTED.gamma_multiply(0.75)),
        };
        ui.painter().text(
            hex_center,
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional((radius * 0.62).clamp(14.0, 20.0)),
            if hovered { ARCANE_CYAN } else { empty_col },
        );
        ui.painter().text(
            egui::pos2(rect.center().x, hex_center.y + radius + 11.0),
            egui::Align2::CENTER_CENTER,
            empty_label,
            egui::FontId::proportional((9.8 * ui_font_scale(ui)).clamp(8.5, 13.0)),
            if hovered { TEXT_LIGHT } else { empty_col },
        );
    }

    (resp, hex_center)
}

/// 繪製 5 連星盤奧術發光連線網（外圈五邊形環 + 中央到 5 顆輔助槽的輻射線）
#[allow(dead_code)]
pub fn paint_constellation_web(
    painter: &egui::Painter,
    center: egui::Pos2,
    support_centers: &[egui::Pos2; 5],
) {
    // 1. Outer pentagon ring connecting the 5 support sockets
    let mut ring: Vec<egui::Pos2> = support_centers.to_vec();
    ring.push(support_centers[0]);
    painter.add(egui::Shape::line(
        ring.clone(),
        egui::Stroke::new(4.5_f32, ARCANE_CYAN.gamma_multiply(0.14)),
    ));
    painter.add(egui::Shape::line(
        ring,
        egui::Stroke::new(1.4_f32, ARCANE_CYAN.gamma_multiply(0.55)),
    ));

    // 2. Radial spokes from center skill hex to each of the 5 support sockets
    for &pt in support_centers {
        painter.line_segment(
            [center, pt],
            egui::Stroke::new(5.0_f32, ARCANE_CYAN.gamma_multiply(0.18)),
        );
        painter.line_segment(
            [center, pt],
            egui::Stroke::new(1.6_f32, ARCANE_CYAN.gamma_multiply(0.78)),
        );
        let mid = egui::pos2(
            center.x + (pt.x - center.x) * 0.55,
            center.y + (pt.y - center.y) * 0.55,
        );
        painter.circle_filled(mid, 2.2, ARCANE_CYAN.gamma_multiply(0.65));
    }
}

/// 91TOB 追憶品質配色：(漸層頂色, 漸層底色, 亮邊框與 3px 底條色)
pub fn memory_quality_colors(
    enhance_level: u32,
) -> (egui::Color32, egui::Color32, egui::Color32) {
    match enhance_level {
        // 普通 (Lv.10~19): 無品質漸層
        0..=19 => (
            egui::Color32::from_rgb(0x0A, 0x0C, 0x10),
            egui::Color32::from_rgb(0x14, 0x17, 0x1E),
            egui::Color32::from_rgb(0x48, 0x4C, 0x56),
        ),
        // 魔法 (Lv.20~29): 青藍漸層 #071B27 -> #22AADD, 邊框 #80E7FF
        20..=29 => (
            egui::Color32::from_rgb(0x07, 0x1B, 0x27),
            egui::Color32::from_rgb(0x22, 0xAA, 0xDD),
            egui::Color32::from_rgb(0x80, 0xE7, 0xFF),
        ),
        // 稀有 (Lv.30~39): 紫韻漸層 #262326 -> #45288E, 邊框 #CC99FF
        30..=39 => (
            egui::Color32::from_rgb(0x26, 0x23, 0x26),
            egui::Color32::from_rgb(0x45, 0x28, 0x8E),
            egui::Color32::from_rgb(0xCC, 0x99, 0xFF),
        ),
        // 卓越 (Lv.40~49): 橙金漸層 #2D1A0B -> #AF622F, 邊框 #FF861C
        40..=49 => (
            egui::Color32::from_rgb(0x2D, 0x1A, 0x0B),
            egui::Color32::from_rgb(0xAF, 0x62, 0x2F),
            egui::Color32::from_rgb(0xFF, 0x86, 0x1C),
        ),
        // 至臻 (Lv.50): 緋紅漸層 #290E0F -> #901B1F, 邊框 #FF2E2E
        _ => (
            egui::Color32::from_rgb(0x29, 0x0E, 0x0F),
            egui::Color32::from_rgb(0x90, 0x1B, 0x1F),
            egui::Color32::from_rgb(0xFF, 0x2E, 0x2E),
        ),
    }
}

/// 復甦詞綴階級對應色（比照 91TOB：T0 紅、T1 橙、T2 紫、T3 藍）
pub fn revival_tier_color(tier: &str) -> egui::Color32 {
    match tier {
        "T0" => egui::Color32::from_rgb(0xEC, 0x30, 0x30),
        "T1" => egui::Color32::from_rgb(0xE1, 0x79, 0x00),
        "T2" => egui::Color32::from_rgb(0xCC, 0x99, 0xFF),
        "T3" => egui::Color32::from_rgb(0x60, 0xA5, 0xFA),
        _ => TEXT_MUTED,
    }
}

/// 繪製 91TOB 風格圓形英雄特性圖示（編年史真實圖片素材 + 選中藍光環 + 右上角打勾徽章 + 右下角特性等級徽章）
pub fn paint_91tob_trait_icon(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    icon_url: &str,
    fallback_name: &str,
    diameter: f32,
    unlocked: bool,
    selected: bool,
    clickable: bool,
    trait_level: Option<u8>,
) -> egui::Response {
    let sense = if clickable && unlocked {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(diameter, diameter), sense);
    let center = rect.center();
    let radius = diameter * 0.5;
    let hovered = resp.hovered() && unlocked;

    // Outer blue glow when selected (matching 91TOB shadow-[0_0_0_1px_rgba(96,165,250,0.45),0_0_18px_rgba(39,110,241,0.38)])
    if selected && unlocked {
        ui.painter().circle_filled(
            center,
            radius + 3.5,
            egui::Color32::from_rgba_unmultiplied(39, 110, 241, 68),
        );
        ui.painter().circle_filled(
            center,
            radius + 1.5,
            egui::Color32::from_rgba_unmultiplied(96, 165, 250, 90),
        );
    } else if hovered {
        ui.painter().circle_filled(
            center,
            radius + 2.0,
            egui::Color32::from_rgba_unmultiplied(96, 165, 250, 48),
        );
    }

    // Dark circular plate
    let bg_col = if unlocked {
        egui::Color32::from_rgb(0x13, 0x16, 0x1F)
    } else {
        egui::Color32::from_rgb(0x0D, 0x0F, 0x14)
    };
    ui.painter().circle_filled(center, radius, bg_col);

    // Draw official TLIDB trait icon inside rounded circle
    let img_rect = rect.shrink(2.0);
    if !icon_url.is_empty() {
        if let Some(tex) = cache.get_or_request(ui.ctx(), icon_url) {
            let tint = if !unlocked {
                egui::Color32::from_rgba_unmultiplied(125, 130, 140, 160)
            } else if selected || hovered {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgba_unmultiplied(195, 200, 212, 210)
            };
            ui.painter().image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                tint,
            );
            // Circular mask ring to cleanly round corners on dark background
            ui.painter().circle_stroke(
                center,
                radius - 1.0,
                egui::Stroke::new(3.0_f32, bg_col),
            );
        } else {
            let abbr: String = fallback_name.chars().take(2).collect();
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                abbr,
                egui::FontId::proportional((diameter * 0.30).clamp(9.5, 13.0)),
                if selected { EMBER_GOLD } else { TEXT_MUTED },
            );
        }
    } else {
        let abbr: String = fallback_name.chars().take(2).collect();
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            abbr,
            egui::FontId::proportional((diameter * 0.30).clamp(9.5, 13.0)),
            if selected { EMBER_GOLD } else { TEXT_MUTED },
        );
    }

    // Crisp outer ring border
    let ring_col = if selected && unlocked {
        egui::Color32::from_rgb(0x60, 0xA5, 0xFA)
    } else if hovered {
        egui::Color32::from_rgb(0x93, 0xC5, 0xFD)
    } else if unlocked {
        egui::Color32::from_rgb(0x3F, 0x44, 0x52)
    } else {
        egui::Color32::from_rgb(0x27, 0x2A, 0x32)
    };
    ui.painter().circle_stroke(
        center,
        radius,
        egui::Stroke::new(if selected && unlocked { 1.8 } else { 1.1_f32 }, ring_col),
    );

    // Top-right 91TOB blue circular checkmark badge when selected & unlocked
    if selected && unlocked {
        let badge_r = (diameter * 0.19).clamp(6.0, 8.0);
        let badge_c = egui::pos2(rect.right() - badge_r * 0.55, rect.top() + badge_r * 0.55);
        ui.painter().circle_filled(
            badge_c,
            badge_r,
            egui::Color32::from_rgb(0x27, 0x6E, 0xF1),
        );
        ui.painter().circle_stroke(
            badge_c,
            badge_r,
            egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(0x9E, 0xD1, 0xFF)),
        );
        // White checkmark strokes
        let p1 = egui::pos2(badge_c.x - badge_r * 0.42, badge_c.y + badge_r * 0.04);
        let p2 = egui::pos2(badge_c.x - badge_r * 0.08, badge_c.y + badge_r * 0.36);
        let p3 = egui::pos2(badge_c.x + badge_r * 0.44, badge_c.y - badge_r * 0.32);
        let check_stroke = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);
        ui.painter().line_segment([p1, p2], check_stroke);
        ui.painter().line_segment([p2, p3], check_stroke);
    }

    // Bottom-right trait level pill badge (synced from Hero Memory level & trait-level affixes)
    if let Some(lv) = trait_level {
        let lv_txt = format!("Lv.{}", lv);
        let pill_w = 24.0_f32;
        let pill_h = 12.0_f32;
        let pill_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - pill_w + 4.0, rect.bottom() - pill_h + 2.0),
            egui::vec2(pill_w, pill_h),
        );
        let (bg, border, txt_col) = if !unlocked || lv == 0 {
            (
                egui::Color32::from_rgba_unmultiplied(16, 17, 22, 230),
                egui::Color32::from_rgb(0x3B, 0x3F, 0x4C),
                TEXT_MUTED,
            )
        } else if lv >= 5 {
            (
                egui::Color32::from_rgba_unmultiplied(24, 20, 12, 240),
                EMBER_GOLD,
                EMBER_GOLD,
            )
        } else {
            (
                egui::Color32::from_rgba_unmultiplied(16, 20, 28, 238),
                egui::Color32::from_rgb(0x60, 0xA5, 0xFA),
                TEXT_LIGHT,
            )
        };
        ui.painter()
            .rect_filled(pill_rect, egui::Rounding::same(6.0), bg);
        ui.painter().rect_stroke(
            pill_rect,
            egui::Rounding::same(6.0),
            egui::Stroke::new(1.0_f32, border),
        );
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            lv_txt,
            egui::FontId::proportional(8.5),
            txt_col,
        );
    }

    resp
}

/// 繪製「甘草前調」專用藥香瓶連動膠囊：[小甘草圖示] — [主動技能 #2 靈藥圖示 + 底部三個扇形弧段]
pub fn paint_licorice_elixir_capsule(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    width: f32,
    lv1_icon_url: &str,
    slot2_icon_url: &str,
    slot2_name: &str,
    herb_active: [bool; 3],
    slot3_unlocked: bool,
) -> egui::Response {
    let w = width.clamp(58.0, 96.0);
    let h = 36.0_f32;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let hovered = resp.hovered();

    // Dark rounded pill capsule
    let pill_bg = if hovered {
        egui::Color32::from_rgb(0x26, 0x29, 0x33)
    } else {
        egui::Color32::from_rgb(0x1E, 0x20, 0x27)
    };
    let pill_border = if hovered {
        egui::Color32::from_rgb(0x4A, 0xDE, 0x80)
    } else {
        egui::Color32::from_rgb(0x32, 0x36, 0x42)
    };
    let rounding = egui::Rounding::same(h * 0.5);
    ui.painter().rect_filled(rect, rounding, pill_bg);
    ui.painter()
        .rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, pill_border));

    // Left small trait circle + connecting line + right skill #2 elixir circle
    let left_r = 8.5_f32;
    let right_r = 12.5_f32;
    let left_c = egui::pos2(rect.left() + 14.5, rect.center().y);
    let right_c = egui::pos2(rect.right() - 17.5, rect.center().y - 1.5);

    // Connecting horizontal line
    if right_c.x - right_r > left_c.x + left_r {
        ui.painter().line_segment(
            [
                egui::pos2(left_c.x + left_r, left_c.y),
                egui::pos2(right_c.x - right_r, left_c.y),
            ],
            egui::Stroke::new(1.3_f32, egui::Color32::from_rgb(0x52, 0x58, 0x66)),
        );
    }

    // Left small circular trait icon
    let left_rect = egui::Rect::from_center_size(left_c, egui::vec2(left_r * 2.0, left_r * 2.0));
    ui.painter()
        .circle_filled(left_c, left_r, egui::Color32::from_rgb(0x12, 0x16, 0x1D));
    if !lv1_icon_url.is_empty() {
        if let Some(tex) = cache.get_or_request(ui.ctx(), lv1_icon_url) {
            ui.painter().image(
                tex.id(),
                left_rect.shrink(1.0),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
    ui.painter().circle_stroke(
        left_c,
        left_r,
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(0x3E, 0x52, 0x45)),
    );

    // Right circular Skill #2 Elixir icon
    let right_rect =
        egui::Rect::from_center_size(right_c, egui::vec2(right_r * 2.0, right_r * 2.0));
    ui.painter()
        .circle_filled(right_c, right_r, egui::Color32::from_rgb(0x11, 0x15, 0x1C));
    let mut drew_skill = false;
    if !slot2_icon_url.is_empty() {
        if let Some(tex) = cache.get_or_request(ui.ctx(), slot2_icon_url) {
            ui.painter().image(
                tex.id(),
                right_rect.shrink(1.5),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            drew_skill = true;
        }
    }
    if !drew_skill {
        let abbr: String = if slot2_name.is_empty() {
            "+".to_string()
        } else {
            slot2_name.chars().take(1).collect()
        };
        ui.painter().text(
            right_c,
            egui::Align2::CENTER_CENTER,
            abbr,
            egui::FontId::proportional(10.5),
            if slot2_name.is_empty() {
                TEXT_MUTED
            } else {
                egui::Color32::from_rgb(0x4A, 0xDE, 0x80)
            },
        );
    }
    let right_ring = if hovered {
        egui::Color32::from_rgb(0x4A, 0xDE, 0x80)
    } else if !slot2_name.is_empty() {
        egui::Color32::from_rgb(0x45, 0x6A, 0x58)
    } else {
        egui::Color32::from_rgb(0x3A, 0x3E, 0x4A)
    };
    ui.painter()
        .circle_stroke(right_c, right_r, egui::Stroke::new(1.2_f32, right_ring));

    // 3 curved bottom sector/arc segments (三個扇形弧點: 左=傷害, 中=防禦, 右=功能)
    let arc_r = right_r + 1.8;
    let seg_angles_deg: [(f32, f32); 3] = [
        (144.0, 114.0), // Left arc: Damage
        (105.0, 75.0),  // Middle arc: Defense
        (66.0, 36.0),   // Right arc: Utility
    ];
    for (i, (a_start, a_end)) in seg_angles_deg.iter().enumerate() {
        let col = if i == 2 && !slot3_unlocked {
            egui::Color32::from_rgb(0x25, 0x28, 0x30)
        } else if herb_active[i] {
            egui::Color32::from_rgb(0x4A, 0xDE, 0x80)
        } else {
            egui::Color32::from_rgb(0x43, 0x48, 0x56)
        };
        let steps = 7;
        let pts: Vec<egui::Pos2> = (0..=steps)
            .map(|s| {
                let t = s as f32 / steps as f32;
                let deg = a_start + (a_end - a_start) * t;
                let rad = deg.to_radians();
                egui::pos2(right_c.x + arc_r * rad.cos(), right_c.y + arc_r * rad.sin())
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(pts, egui::Stroke::new(3.0_f32, col)));
    }

    resp
}

/// 繪製 91TOB 風格英雄追憶方格（真實複製的 91TOB 追憶圖示 + 品質垂直漸層 + 1px 亮框 + 3px 底部品質條）
pub fn paint_91tob_memory_slot(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    size: f32,
    icon_key: &str,
    enhance_level: u32,
    unlocked: bool,
    equipped: bool,
    enabled: bool,
    has_revival: bool,
    clickable: bool,
) -> egui::Response {
    let sense = if clickable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
    let hovered = resp.hovered() && unlocked && clickable;

    if equipped && unlocked {
        let (top_col, bot_col, accent_col) = memory_quality_colors(enhance_level);
        // Smooth vertical quality gradient (10 bands)
        let bands = 10;
        let band_h = rect.height() / (bands as f32);
        for i in 0..bands {
            let t = ((i as f32) + 0.5) / (bands as f32);
            let col = lerp_color(top_col, bot_col, t);
            let col = if enabled {
                col
            } else {
                col.gamma_multiply(0.45)
            };
            let b_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top() + (i as f32) * band_h),
                egui::pos2(rect.right(), rect.top() + ((i + 1) as f32) * band_h + 0.5),
            );
            ui.painter().rect_filled(b_rect, egui::Rounding::ZERO, col);
        }

        // Actual 91TOB memory icon (.webp)
        let icon_rect = rect.shrink(size * 0.08);
        if let Some(tex) = cache.get_or_request(ui.ctx(), icon_key) {
            let tint = if enabled {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgba_unmultiplied(140, 140, 140, 160)
            };
            ui.painter().image(
                tex.id(),
                icon_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                tint,
            );
        }

        // 3px bright quality bottom bar (91TOB signature!)
        let bar_col = if enabled {
            accent_col
        } else {
            accent_col.gamma_multiply(0.45)
        };
        let bar_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - 3.0),
            egui::pos2(rect.right(), rect.bottom()),
        );
        ui.painter()
            .rect_filled(bar_rect, egui::Rounding::ZERO, bar_col);

        // 1px bright inset border
        let border_col = if hovered {
            egui::Color32::WHITE
        } else {
            bar_col
        };
        ui.painter().rect_stroke(
            rect,
            egui::Rounding::same(2.0),
            egui::Stroke::new(if hovered { 1.6 } else { 1.1_f32 }, border_col),
        );

        // Top-left crescent moon badge if this memory has a 復甦詞綴!
        if has_revival {
            let m_c = egui::pos2(rect.left() + 9.0, rect.top() + 9.0);
            ui.painter().circle_filled(
                m_c,
                6.0,
                egui::Color32::from_rgba_unmultiplied(12, 14, 22, 210),
            );
            ui.painter().circle_filled(
                m_c,
                4.2,
                egui::Color32::from_rgb(0xFF, 0xC8, 0x57),
            );
            ui.painter().circle_filled(
                egui::pos2(m_c.x + 2.0, m_c.y - 1.2),
                3.6,
                egui::Color32::from_rgba_unmultiplied(12, 14, 22, 235),
            );
        }
    } else if unlocked {
        // Unlocked empty slot: 91TOB dashed dark square with centered '+'
        let fill_col = if hovered {
            egui::Color32::from_rgb(0x14, 0x18, 0x22)
        } else {
            egui::Color32::from_rgb(0x06, 0x06, 0x07)
        };
        let border_col = if hovered {
            egui::Color32::from_rgb(0x60, 0xA5, 0xFA)
        } else {
            egui::Color32::from_rgb(0x35, 0x35, 0x38)
        };
        ui.painter()
            .rect_filled(rect, egui::Rounding::same(2.0), fill_col);
        // Dashed border segments
        let dash = 5.0_f32;
        let gap = 3.5_f32;
        let stroke = egui::Stroke::new(1.1_f32, border_col);
        let mut x = rect.left();
        while x < rect.right() {
            let x2 = (x + dash).min(rect.right());
            ui.painter()
                .line_segment([egui::pos2(x, rect.top()), egui::pos2(x2, rect.top())], stroke);
            ui.painter().line_segment(
                [egui::pos2(x, rect.bottom()), egui::pos2(x2, rect.bottom())],
                stroke,
            );
            x += dash + gap;
        }
        let mut y = rect.top();
        while y < rect.bottom() {
            let y2 = (y + dash).min(rect.bottom());
            ui.painter()
                .line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.left(), y2)], stroke);
            ui.painter().line_segment(
                [egui::pos2(rect.right(), y), egui::pos2(rect.right(), y2)],
                stroke,
            );
            y += dash + gap;
        }
        // Centered '+'
        let plus_len = (size * 0.14).clamp(5.0, 9.0);
        let plus_col = if hovered {
            egui::Color32::from_rgb(0x93, 0xC5, 0xFD)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 95)
        };
        let p_stroke = egui::Stroke::new(1.6_f32, plus_col);
        let c = rect.center();
        ui.painter().line_segment(
            [egui::pos2(c.x - plus_len, c.y), egui::pos2(c.x + plus_len, c.y)],
            p_stroke,
        );
        ui.painter().line_segment(
            [egui::pos2(c.x, c.y - plus_len), egui::pos2(c.x, c.y + plus_len)],
            p_stroke,
        );
    } else {
        // Locked slot (prereq not equipped)
        ui.painter().rect(
            rect,
            egui::Rounding::same(2.0),
            egui::Color32::from_rgb(0x0B, 0x0C, 0x10),
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x23, 0x25, 0x2C)),
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "🔒",
            egui::FontId::proportional((size * 0.28).clamp(11.0, 15.0)),
            TEXT_MUTED.gamma_multiply(0.55),
        );
    }

    resp
}
