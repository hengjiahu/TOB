use crate::assets::IconCache;
use crate::models::SupportGem;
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

/// 繪製 Style C 齒輪六角核心主動技能槽
pub fn paint_geared_hex_socket(
    ui: &mut egui::Ui,
    cache: &mut IconCache,
    url: &str,
    label: &str,
    radius: f32,
) -> (egui::Response, egui::Pos2) {
    let size = egui::vec2(radius * 2.55, radius * 2.55);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let center = rect.center();
    let hovered = response.hovered();

    // 1. Steampunk gear teeth ring (12 teeth)
    let teeth = 12;
    let outer_r = radius * 1.18;
    let inner_r = radius * 1.02;
    for i in 0..teeth {
        let a = (i as f32) * std::f32::consts::TAU / (teeth as f32);
        let p = egui::pos2(center.x + outer_r * a.cos(), center.y + outer_r * a.sin());
        ui.painter().circle_filled(p, 5.2, BRONZE_BORDER);
        ui.painter().circle_stroke(p, 5.2, egui::Stroke::new(1.0_f32, BRONZE_DARK));
    }
    ui.painter().circle(
        center,
        inner_r,
        egui::Color32::from_rgb(38, 34, 36),
        egui::Stroke::new(3.0_f32, BRONZE_BORDER),
    );

    // 2. Glowing Arcane Cyan Hexagon
    let hex_pts = |r: f32| -> Vec<egui::Pos2> {
        (0..6)
            .map(|i| {
                let angle = std::f32::consts::FRAC_PI_3 * (i as f32) - std::f32::consts::FRAC_PI_2;
                egui::pos2(center.x + r * angle.cos(), center.y + r * angle.sin())
            })
            .collect()
    };

    ui.painter().add(egui::Shape::convex_polygon(
        hex_pts(radius * 0.96),
        ARCANE_CYAN.gamma_multiply(if hovered { 0.32 } else { 0.18 }),
        egui::Stroke::NONE,
    ));
    ui.painter().add(egui::Shape::convex_polygon(
        hex_pts(radius * 0.88),
        BG_INNER_CARD,
        egui::Stroke::new(2.4_f32, ARCANE_CYAN),
    ));

    // 3. Skill icon inside hexagon
    let img_rect = egui::Rect::from_center_size(center, egui::vec2(radius * 1.25, radius * 1.25));
    if let Some(tex) = cache.get_or_request(ui.ctx(), url) {
        egui::Image::new(tex)
            .rounding(egui::Rounding::same(8.0))
            .paint_at(ui, img_rect);
    } else {
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(11.5),
            TEXT_LIGHT,
        );
    }

    let right_anchor = egui::pos2(center.x + outer_r + 2.0, center.y);
    (response, right_anchor)
}

/// 繪製青藍發光電路導線（連接六角主技能到上3下2共5顆輔助寶石）
pub fn paint_cyan_circuit_lines(
    painter: &egui::Painter,
    start: egui::Pos2,
    top_centers: &[egui::Pos2],
    bot_centers: &[egui::Pos2],
) {
    let draw_glow_path = |pts: Vec<egui::Pos2>| {
        painter.add(egui::Shape::line(
            pts.clone(),
            egui::Stroke::new(5.0_f32, ARCANE_CYAN.gamma_multiply(0.22)),
        ));
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new(1.8_f32, ARCANE_CYAN.gamma_multiply(0.9)),
        ));
    };

    if let Some(first_top) = top_centers.first() {
        let mid_x = start.x + (first_top.x - start.x) * 0.45;
        let mut path = vec![
            egui::pos2(start.x, start.y - 6.0),
            egui::pos2(mid_x, start.y - 6.0),
            egui::pos2(mid_x + 8.0, first_top.y),
        ];
        path.extend_from_slice(top_centers);
        draw_glow_path(path);
    }

    if let Some(first_bot) = bot_centers.first() {
        let mid_x = start.x + (first_bot.x - start.x) * 0.45;
        let mut path = vec![
            egui::pos2(start.x, start.y + 6.0),
            egui::pos2(mid_x, start.y + 6.0),
            egui::pos2(mid_x + 8.0, first_bot.y),
        ];
        path.extend_from_slice(bot_centers);
        draw_glow_path(path);
    }
}

/// 繪製單顆發光圓形輔助寶石槽
pub fn paint_support_gem_socket(
    ui: &mut egui::Ui,
    slot_idx: usize,
    name: Option<&str>,
    more_pct: Option<f64>,
) -> (egui::Response, egui::Pos2) {
    let gem_colors = [
        ARCANE_CYAN,
        egui::Color32::from_rgb(96, 156, 255),
        EMBER_ORANGE,
        RARITY_PRECIOUS,
        EMBER_GOLD,
    ];
    let gem_col = gem_colors[slot_idx % gem_colors.len()];
    let active = more_pct.is_some();

    let (rect, resp) = ui.allocate_exact_size(egui::vec2(78.0, 68.0), egui::Sense::click());
    let center = egui::pos2(rect.center().x, rect.top() + 24.0);
    let hovered = resp.hovered();

    if active || hovered {
        ui.painter().circle_filled(
            center,
            23.0,
            gem_col.gamma_multiply(if hovered { 0.30 } else { 0.16 }),
        );
    }
    // Outer metallic ring
    ui.painter().circle(
        center,
        20.5,
        BG_INNER_CARD,
        egui::Stroke::new(
            if active || hovered { 2.2_f32 } else { 1.3_f32 },
            if active { gem_col } else { STEEL_BORDER },
        ),
    );
    // Inner luminous core
    if let Some(m) = more_pct {
        ui.painter().circle_filled(center, 15.5, gem_col.gamma_multiply(0.24));
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            format!("+{:.0}%", m),
            egui::FontId::proportional(11.5),
            TEXT_LIGHT,
        );
        let lbl = name.unwrap_or("輔助");
        ui.painter().text(
            egui::pos2(rect.center().x, rect.bottom() - 8.0),
            egui::Align2::CENTER_CENTER,
            lbl,
            egui::FontId::proportional(11.0),
            if hovered { TEXT_LIGHT } else { TEXT_MUTED },
        );
    } else {
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional(17.0),
            TEXT_MUTED,
        );
        ui.painter().text(
            egui::pos2(rect.center().x, rect.bottom() - 8.0),
            egui::Align2::CENTER_CENTER,
            "空輔助槽",
            egui::FontId::proportional(10.5),
            TEXT_MUTED.gamma_multiply(0.75),
        );
    }

    (resp, center)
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
        ui.colored_label(color, egui::RichText::new(icon).size(13.0));
        ui.label(egui::RichText::new(label).size(12.5).color(TEXT_LIGHT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status = if value_pct >= cap_pct {
                format!("{:.0}% (MAX)", value_pct)
            } else {
                format!("{:.0}%", value_pct)
            };
            ui.colored_label(
                if value_pct >= cap_pct { color } else { TEXT_LIGHT },
                egui::RichText::new(status).size(12.0).strong(),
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

/// 繪製 5 連星盤六角輔助技能槽（內嵌真實 TLIDB 輔助圖示 + 下方名稱與 +XX% 倍率）
#[allow(dead_code)]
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
    let gem_col = gem_colors[slot_idx % gem_colors.len()];
    let active = gem.is_some();

    let width = (radius * 2.45).max(78.0);
    let height = radius * 2.15 + 28.0;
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
        let img_rect =
            egui::Rect::from_center_size(hex_center, egui::vec2(radius * 1.26, radius * 1.26));
        if !g.icon_url.is_empty() {
            if let Some(tex) = cache.get_or_request(ui.ctx(), &g.icon_url) {
                paint_image_cover(ui, tex, img_rect, radius * 0.26, 0.5);
            } else {
                ui.painter().text(
                    hex_center,
                    egui::Align2::CENTER_CENTER,
                    format!("+{:.0}%", g.more_pct),
                    egui::FontId::proportional(11.0),
                    TEXT_LIGHT,
                );
            }
        } else {
            ui.painter().text(
                hex_center,
                egui::Align2::CENTER_CENTER,
                format!("+{:.0}%", g.more_pct),
                egui::FontId::proportional(11.0),
                TEXT_LIGHT,
            );
        }

        // Crisp border overlay
        ui.painter().add(egui::Shape::convex_polygon(
            hex_points(hex_center, radius * 0.96),
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(if hovered { 2.3_f32 } else { 2.0_f32 }, border_col),
        ));

        // Support name + More % underneath
        ui.painter().text(
            egui::pos2(rect.center().x, hex_center.y + radius + 9.0),
            egui::Align2::CENTER_CENTER,
            &g.name,
            egui::FontId::proportional(10.5),
            if hovered { TEXT_LIGHT } else { TEXT_LIGHT.gamma_multiply(0.9) },
        );
        ui.painter().text(
            egui::pos2(rect.center().x, hex_center.y + radius + 21.0),
            egui::Align2::CENTER_CENTER,
            format!("+{:.0}%", g.more_pct),
            egui::FontId::proportional(10.0),
            gem_col,
        );
    } else {
        ui.painter().text(
            hex_center,
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional((radius * 0.62).clamp(14.0, 20.0)),
            if hovered { ARCANE_CYAN } else { TEXT_MUTED },
        );
        ui.painter().text(
            egui::pos2(rect.center().x, hex_center.y + radius + 11.0),
            egui::Align2::CENTER_CENTER,
            "空輔助槽",
            egui::FontId::proportional(10.0),
            TEXT_MUTED.gamma_multiply(0.75),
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
