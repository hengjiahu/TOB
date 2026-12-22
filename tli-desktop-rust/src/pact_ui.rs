use crate::pacts::{
    evaluate_pact_board, find_destiny, is_ring_slot_medium, ring_node_def_for, DualKismetStatus,
    PactBoard, PactNodeRef, UndeterminedChildKind, MAX_UNDETERMINED_CHILD_SLOTS,
};
use crate::tlidb_pacts::{
    DestinyType, DESTINY_DEFS, PACTSPIRIT_DEFS, UNDETERMINED_FATE_DEFAULT_AFFIX,
    UNDETERMINED_FATE_ICON_URL,
};
use crate::assets::IconCache;
use crate::ui_widgets::{
    ARCANE_CYAN, BG_INNER_CARD, BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD, EMBER_ORANGE, GREEN_UP,
    RARITY_PRECIOUS, RED_DOWN, STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PactRightTab {
    Editor,
    Overview,
}

pub struct PactUiState {
    pub selected_node: PactNodeRef,
    pub right_tab: PactRightTab,
    pub pact_search: String,
    pub destiny_search: String,
    pub destiny_type_filter: usize, // 0=全部, 1=中型宿命, 2=天命, 3=雙生天命
    pub status_msg: Option<(String, bool)>,
}

impl Default for PactUiState {
    fn default() -> Self {
        Self {
            selected_node: PactNodeRef::Core(0),
            right_tab: PactRightTab::Editor,
            pact_search: String::new(),
            destiny_search: String::new(),
            destiny_type_filter: 0,
            status_msg: None,
        }
    }
}

impl PactUiState {
    fn selected_sector(&self) -> usize {
        match self.selected_node {
            PactNodeRef::Core(s)
            | PactNodeRef::Ring(s, _)
            | PactNodeRef::UndeterminedRoot(s)
            | PactNodeRef::UndeterminedChild(s, _) => s.min(2),
        }
    }
}

/// 渲染滿版「🐾 契靈天命」遊戲內三扇區星盤編輯器
pub fn show_pact_board_editor(
    ui: &mut egui::Ui,
    board: &mut PactBoard,
    state: &mut PactUiState,
    icon_cache: &mut IconCache,
) -> bool {
    let mut changed = false;
    let eval = evaluate_pact_board(board);

    let total_w = ui.available_width().max(720.0);
    let total_h = ui.available_height().max(520.0);

    let right_w = if total_w >= 1120.0 {
        350.0_f32
    } else if total_w >= 920.0 {
        310.0_f32
    } else {
        280.0_f32
    };
    let gap = 10.0_f32;
    let canvas_w = (total_w - right_w - gap).max(400.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── 左側：遊戲內三扇區契約天命星盤 ──
        ui.allocate_ui_with_layout(
            egui::vec2(canvas_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(canvas_w);
                if paint_constellation_board(ui, board, state, &eval, icon_cache, canvas_w, total_h)
                {
                    changed = true;
                }
            },
        );

        // ── 右側：節點編輯器 / 契約總覽面板 ──
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(right_w);
                if render_right_panel(ui, board, state, &eval, icon_cache, right_w, total_h) {
                    changed = true;
                }
            },
        );
    });

    changed
}

fn paint_constellation_board(
    ui: &mut egui::Ui,
    board: &mut PactBoard,
    state: &mut PactUiState,
    eval: &crate::pacts::PactBoardEval,
    icon_cache: &mut IconCache,
    canvas_w: f32,
    canvas_h: f32,
) -> bool {
    let mut changed = false;

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(13, 21, 38))
        .stroke(egui::Stroke::new(1.2_f32, STEEL_BORDER))
        .rounding(egui::Rounding::same(8.0))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2((canvas_w - 2.4).max(360.0), (canvas_h - 2.4).max(480.0)),
                egui::Sense::hover(),
            );
            let painter = ui.painter_at(rect);

            // 1. Celestial deep-blue / dark-gold background layers
            let center = egui::pos2(rect.center().x, rect.center().y + 4.0);
            let radius_max = (rect.width().min(rect.height()) * 0.455).clamp(165.0, 320.0);

            // Subtle radial glow circles
            for &(frac, alpha) in &[(1.02_f32, 18u8), (0.76, 22), (0.48, 28), (0.24, 34)] {
                painter.circle_filled(
                    center,
                    radius_max * frac,
                    egui::Color32::from_rgba_unmultiplied(36, 86, 168, alpha),
                );
            }
            // Concentric orbital rings
            for &frac in &[0.36_f32, 0.64, 0.90] {
                painter.circle_stroke(
                    center,
                    radius_max * frac,
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(110, 160, 230, 28),
                    ),
                );
            }
            // 3 sector divider lines (-90°, +30°, +150°)
            for &div_deg in &[-90.0_f32, 30.0, 150.0] {
                let rad = div_deg.to_radians();
                let p1 = egui::pos2(
                    center.x + radius_max * 0.16 * rad.cos(),
                    center.y + radius_max * 0.16 * rad.sin(),
                );
                let p2 = egui::pos2(
                    center.x + radius_max * 1.02 * rad.cos(),
                    center.y + radius_max * 1.02 * rad.sin(),
                );
                painter.line_segment(
                    [p1, p2],
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(120, 175, 240, 36),
                    ),
                );
            }

            // 2. Central Dark Triangle Emblem (3 vertices at -150° Top-Left, -30° Top-Right, +90° Bottom)
            // Note: in screen coords, -90° is UP, +90° is DOWN.
            let sector_base_degs: [f32; 3] = [-150.0, -30.0, 90.0];
            let tri_r = (radius_max * 0.25).clamp(44.0, 74.0);
            // Outer black triangle slightly rotated to match the in-game emblem pointing up/bottom-left/bottom-right
            let tri_outer_degs: [f32; 3] = [-90.0, 30.0, 150.0];
            let tri_pts: Vec<egui::Pos2> = tri_outer_degs
                .iter()
                .map(|d| {
                    let r = d.to_radians();
                    egui::pos2(
                        center.x + tri_r * 1.18 * r.cos(),
                        center.y + tri_r * 1.18 * r.sin(),
                    )
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(
                tri_pts.clone(),
                egui::Color32::from_rgba_unmultiplied(8, 12, 22, 235),
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(76, 130, 200)),
            ));
            // Inner arcane rune circle inside triangle
            painter.circle_stroke(
                center,
                tri_r * 0.56,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(56, 120, 196)),
            );

            // Precompute all sector node positions
            let mut clickable_nodes: Vec<(PactNodeRef, egui::Pos2, f32, String)> = Vec::new();
            let line_bright = egui::Color32::from_rgba_unmultiplied(230, 240, 255, 195);
            let line_dim = egui::Color32::from_rgba_unmultiplied(110, 140, 185, 95);
            let line_purple = egui::Color32::from_rgba_unmultiplied(195, 135, 255, 220);

            let polar = |r: f32, deg: f32| -> egui::Pos2 {
                let rad = deg.to_radians();
                egui::pos2(center.x + r * rad.cos(), center.y + r * rad.sin())
            };

            let r_avatar = (radius_max * 0.165).clamp(30.0, 50.0);
            let r_core = radius_max * 0.42;
            let r_undet = radius_max * 0.42;
            let r_s1 = radius_max * 0.65;
            let r_s2 = radius_max * 0.80;
            let r_med = radius_max * 0.93;
            let r_child = radius_max * 0.72;

            let sz_avatar = (radius_max * 0.088).clamp(18.0, 25.0);
            let sz_core = (radius_max * 0.082).clamp(16.0, 23.0);
            let sz_med = (radius_max * 0.064).clamp(13.0, 18.0);
            let sz_small = (radius_max * 0.050).clamp(10.0, 14.5);

            // Branch angle offsets relative to sector base_deg:
            // Branch 0 (CCW): -38° -> -45° -> -35°
            // Branch 1 (Mid):  -4° ->  +2° ->  +0° (or arc along outer ring)
            // Branch 2 (CW):  +32° -> +43° -> +36°
            let branch_angles: [[f32; 3]; 3] = [
                [-36.0, -47.0, -34.0],
                [-10.0, 0.0, 10.0],
                [36.0, 47.0, 34.0],
            ];

            // Pass A: Draw connecting lines first so nodes sit cleanly on top
            for (s_idx, sec) in board.sectors.iter().enumerate() {
                let base = sector_base_degs[s_idx];
                let has_pact = sec.pact_def().is_some();
                let stroke = egui::Stroke::new(2.2_f32, if has_pact { line_bright } else { line_dim });

                let p_avatar = polar(r_avatar, base);
                let p_core = polar(r_core, base - 10.0);
                let p_undet = polar(r_undet, base + 14.0);

                // Avatar -> Core & Avatar -> Undetermined
                painter.line_segment([p_avatar, p_core], stroke);
                painter.line_segment(
                    [p_core, p_undet],
                    egui::Stroke::new(
                        2.0_f32,
                        if sec.undetermined_enabled {
                            line_purple
                        } else if has_pact {
                            line_bright
                        } else {
                            line_dim
                        },
                    ),
                );

                // 3 branches from Core: s1 -> s2 -> med
                for b in 0..3 {
                    let p_s1 = polar(r_s1, base + branch_angles[b][0]);
                    let p_s2 = polar(r_s2, base + branch_angles[b][1]);
                    let p_m = polar(r_med, base + branch_angles[b][2]);
                    painter.line_segment([p_core, p_s1], stroke);
                    painter.line_segment([p_s1, p_s2], stroke);
                    painter.line_segment([p_s2, p_m], stroke);
                }

                // Undetermined Fate expanded child chain (1..=5 nodes arcing outward!)
                if sec.undetermined_enabled && !sec.undetermined_children.is_empty() {
                    let n = sec.undetermined_children.len().min(MAX_UNDETERMINED_CHILD_SLOTS);
                    let mut prev = p_undet;
                    for c in 0..n {
                        let frac = if n == 1 {
                            0.5_f32
                        } else {
                            c as f32 / (n - 1) as f32
                        };
                        let ang = base + 12.0 + (frac - 0.5) * 38.0;
                        let rr = r_child + (if c % 2 == 1 { 16.0 } else { -4.0 });
                        let pt = polar(rr, ang);
                        painter.line_segment([prev, pt], egui::Stroke::new(2.4_f32, line_purple));
                        prev = pt;
                    }
                }
            }

            // Pass B: Draw all nodes & register click hitboxes
            for (s_idx, sec) in board.sectors.iter().enumerate() {
                let base = sector_base_degs[s_idx];
                let pact_opt = sec.pact_def();
                let sec_selected = state.selected_sector() == s_idx;

                // B1. Pactspirit Portrait on central triangle vertex
                let p_avatar = polar(r_avatar, base);
                let avatar_selected = state.selected_node == PactNodeRef::Core(s_idx);
                let border_col = if avatar_selected {
                    EMBER_GOLD
                } else if sec_selected {
                    ARCANE_CYAN
                } else if pact_opt.is_some() {
                    BRONZE_BORDER
                } else {
                    STEEL_BORDER
                };
                draw_round_node(
                    ui,
                    &painter,
                    icon_cache,
                    p_avatar,
                    sz_avatar,
                    pact_opt.map(|p| p.portrait_url).unwrap_or(""),
                    pact_opt.map(|p| p.name).unwrap_or("+"),
                    border_col,
                    avatar_selected,
                    egui::Color32::from_rgb(20, 26, 40),
                );

                // Level badge + Name label under portrait
                if let Some(pact) = pact_opt {
                    let badge_pos = egui::pos2(p_avatar.x - sz_avatar * 0.72, p_avatar.y - sz_avatar * 0.72);
                    painter.circle_filled(badge_pos, 9.0, egui::Color32::from_rgb(26, 20, 12));
                    painter.circle_stroke(badge_pos, 9.0, egui::Stroke::new(1.2_f32, EMBER_GOLD));
                    painter.text(
                        badge_pos,
                        egui::Align2::CENTER_CENTER,
                        format!("{}", sec.level.clamp(1, 6)),
                        egui::FontId::proportional(10.5),
                        EMBER_GOLD,
                    );
                    painter.text(
                        egui::pos2(p_avatar.x, p_avatar.y + sz_avatar + 9.0),
                        egui::Align2::CENTER_CENTER,
                        pact.name,
                        egui::FontId::proportional(10.5),
                        TEXT_LIGHT,
                    );
                } else {
                    painter.text(
                        egui::pos2(p_avatar.x, p_avatar.y + sz_avatar + 9.0),
                        egui::Align2::CENTER_CENTER,
                        format!("契靈 {}", s_idx + 1),
                        egui::FontId::proportional(10.0),
                        TEXT_MUTED,
                    );
                }
                let tip_av = pact_opt
                    .map(|p| {
                        format!(
                            "【{}】Lv.{} ({}·{})\n{}\n點擊切換契靈或調整等級",
                            p.name,
                            sec.level.clamp(1, 6),
                            p.rarity,
                            p.category,
                            p.overview
                        )
                    })
                    .unwrap_or_else(|| format!("扇區 {}：點擊選擇契靈", s_idx + 1));
                clickable_nodes.push((PactNodeRef::Core(s_idx), p_avatar, sz_avatar + 3.0, tip_av));

                // B2. Core Large Node
                let p_core = polar(r_core, base - 10.0);
                let core_selected = state.selected_node == PactNodeRef::Core(s_idx);
                draw_round_node(
                    ui,
                    &painter,
                    icon_cache,
                    p_core,
                    sz_core,
                    pact_opt.map(|p| p.core_icon_url).unwrap_or(""),
                    "核",
                    if core_selected {
                        EMBER_GOLD
                    } else if pact_opt.is_some() {
                        EMBER_ORANGE
                    } else {
                        STEEL_DARK
                    },
                    core_selected,
                    egui::Color32::from_rgb(36, 26, 14),
                );
                let tip_core = pact_opt
                    .map(|p| {
                        let lv = sec.level.clamp(1, 6);
                        format!(
                            "【核心天賦】{} (Lv.{})\n{}",
                            p.core_name,
                            lv,
                            p.core_levels[(lv - 1) as usize]
                        )
                    })
                    .unwrap_or_else(|| "核心天賦節點（請先選擇契靈）".into());
                clickable_nodes.push((PactNodeRef::Core(s_idx), p_core, sz_core + 3.0, tip_core));

                // B3. Undetermined Fate Root Node
                let p_undet = polar(r_undet, base + 14.0);
                let undet_sel = state.selected_node == PactNodeRef::UndeterminedRoot(s_idx);
                draw_round_node(
                    ui,
                    &painter,
                    icon_cache,
                    p_undet,
                    sz_med * 0.92,
                    UNDETERMINED_FATE_ICON_URL,
                    "未",
                    if undet_sel {
                        EMBER_GOLD
                    } else if sec.undetermined_enabled {
                        RARITY_PRECIOUS
                    } else {
                        egui::Color32::from_rgb(138, 102, 200)
                    },
                    undet_sel,
                    egui::Color32::from_rgb(32, 18, 52),
                );
                let tip_undet = if sec.undetermined_enabled {
                    format!(
                        "【未定宿命（已展開 {} 個子槽位）】\n點擊配置小型/中型子槽位數量（至多 5 個）",
                        sec.undetermined_children.len()
                    )
                } else {
                    format!(
                        "【未定宿命（未展開）】\n默認效果：{}\n點擊展開額外命運子槽位（突破 9小/4中 上限）",
                        UNDETERMINED_FATE_DEFAULT_AFFIX
                    )
                };
                clickable_nodes.push((
                    PactNodeRef::UndeterminedRoot(s_idx),
                    p_undet,
                    sz_med + 2.0,
                    tip_undet,
                ));

                // B4. 9 Ring Nodes (3 branches × [s1, s2, med])
                for b in 0..3 {
                    let ring_idxs = [b * 3, b * 3 + 1, b * 3 + 2];
                    let radii = [r_s1, r_s2, r_med];
                    for step in 0..3 {
                        let r_idx = ring_idxs[step];
                        let is_med = is_ring_slot_medium(r_idx);
                        let pt = polar(radii[step], base + branch_angles[b][step]);
                        let nr = if is_med { sz_med } else { sz_small };
                        let node_ref = PactNodeRef::Ring(s_idx, r_idx);
                        let is_sel = state.selected_node == node_ref;

                        let ov_def = sec.ring_overrides[r_idx]
                            .as_deref()
                            .and_then(find_destiny);
                        let dual_st = eval
                            .dual_status_by_node
                            .get(&(s_idx, r_idx, false))
                            .copied()
                            .unwrap_or(DualKismetStatus::NotDual);

                        let (icon_url, fallback, border_c, fill_c, tip) = if let Some(d) = ov_def {
                            let bc = if is_sel {
                                EMBER_GOLD
                            } else {
                                match dual_st {
                                    DualKismetStatus::ActivePaired => GREEN_UP,
                                    DualKismetStatus::Unpaired => egui::Color32::from_rgb(245, 195, 65),
                                    DualKismetStatus::OverLimit => RED_DOWN,
                                    DualKismetStatus::NotDual => {
                                        if is_med {
                                            RARITY_PRECIOUS
                                        } else {
                                            ARCANE_CYAN
                                        }
                                    }
                                }
                            };
                            let dual_note = match dual_st {
                                DualKismetStatus::ActivePaired => "\n✅ 雙生天命已配對生效",
                                DualKismetStatus::Unpaired => "\n⚠ 雙生天命尚未配對（需裝滿 2 個）",
                                DualKismetStatus::OverLimit => "\n⛔ 雙生天命超過 2 個上限（未生效）",
                                DualKismetStatus::NotDual => "",
                            };
                            (
                                d.icon_url,
                                if is_med { "中" } else { "小" },
                                bc,
                                egui::Color32::from_rgb(38, 26, 56),
                                format!(
                                    "【已覆蓋 · {}】{}\n{}{}\n點擊更換或恢復默認天賦",
                                    d.destiny_type.label_zh(),
                                    d.name,
                                    d.affix_text,
                                    dual_note
                                ),
                            )
                        } else if let Some(pact) = pact_opt {
                            let rdef = ring_node_def_for(pact, r_idx);
                            (
                                rdef.icon_url,
                                if is_med { "中" } else { "小" },
                                if is_sel {
                                    EMBER_GOLD
                                } else if is_med {
                                    BRONZE_BORDER
                                } else {
                                    egui::Color32::from_rgb(90, 130, 180)
                                },
                                egui::Color32::from_rgb(18, 30, 48),
                                format!(
                                    "【默認契靈天賦 · {}】{}\n{}\n點擊使用{}命運覆蓋",
                                    if is_med { "中型" } else { "小型" },
                                    rdef.name,
                                    rdef.affix_text,
                                    if is_med { "中型/天命/雙生" } else { "小型" }
                                ),
                            )
                        } else {
                            (
                                "",
                                if is_med { "中" } else { "小" },
                                if is_sel { EMBER_GOLD } else { STEEL_DARK },
                                egui::Color32::from_rgb(16, 22, 34),
                                format!(
                                    "{}節點（點擊可預先覆蓋命運或先選擇契靈）",
                                    if is_med { "中型" } else { "小型" }
                                ),
                            )
                        };

                        draw_round_node(
                            ui,
                            &painter,
                            icon_cache,
                            pt,
                            nr,
                            icon_url,
                            fallback,
                            border_c,
                            is_sel,
                            fill_c,
                        );
                        clickable_nodes.push((node_ref, pt, nr + 2.5, tip));
                    }
                }

                // B5. Undetermined Fate Expanded Child Nodes
                if sec.undetermined_enabled && !sec.undetermined_children.is_empty() {
                    let n = sec.undetermined_children.len().min(MAX_UNDETERMINED_CHILD_SLOTS);
                    for c in 0..n {
                        let ch = &sec.undetermined_children[c];
                        let is_med = ch.kind.is_medium();
                        let frac = if n == 1 {
                            0.5_f32
                        } else {
                            c as f32 / (n - 1) as f32
                        };
                        let ang = base + 12.0 + (frac - 0.5) * 38.0;
                        let rr = r_child + (if c % 2 == 1 { 16.0 } else { -4.0 });
                        let pt = polar(rr, ang);
                        let nr = if is_med { sz_med * 0.92 } else { sz_small * 0.96 };
                        let node_ref = PactNodeRef::UndeterminedChild(s_idx, c);
                        let is_sel = state.selected_node == node_ref;

                        let d_opt = ch.destiny_id.as_deref().and_then(find_destiny);
                        let dual_st = eval
                            .dual_status_by_node
                            .get(&(s_idx, c, true))
                            .copied()
                            .unwrap_or(DualKismetStatus::NotDual);
                        let bc = if is_sel {
                            EMBER_GOLD
                        } else if d_opt.is_some() {
                            match dual_st {
                                DualKismetStatus::ActivePaired => GREEN_UP,
                                DualKismetStatus::Unpaired => egui::Color32::from_rgb(245, 195, 65),
                                DualKismetStatus::OverLimit => RED_DOWN,
                                DualKismetStatus::NotDual => RARITY_PRECIOUS,
                            }
                        } else {
                            egui::Color32::from_rgb(145, 95, 220)
                        };
                        let tip = if let Some(d) = d_opt {
                            format!(
                                "【未定擴充 #{} · {}】{}\n{}",
                                c + 1,
                                ch.kind.label_zh(),
                                d.name,
                                d.affix_text
                            )
                        } else {
                            format!(
                                "【未定擴充 #{} · {}】空槽位\n點擊安裝命運",
                                c + 1,
                                ch.kind.label_zh()
                            )
                        };
                        draw_round_node(
                            ui,
                            &painter,
                            icon_cache,
                            pt,
                            nr,
                            d_opt.map(|d| d.icon_url).unwrap_or(""),
                            if is_med { "+中" } else { "+小" },
                            bc,
                            is_sel,
                            egui::Color32::from_rgb(36, 18, 60),
                        );
                        clickable_nodes.push((node_ref, pt, nr + 2.5, tip));
                    }
                }
            }

            // Pass C: Interactive click & hover handling on every node
            for (node_ref, pt, hit_r, tip) in clickable_nodes {
                let hit_rect = egui::Rect::from_center_size(pt, egui::vec2(hit_r * 2.0, hit_r * 2.0));
                let resp = ui.interact(
                    hit_rect,
                    ui.make_persistent_id(("pact_node", format!("{:?}", node_ref))),
                    egui::Sense::click(),
                );
                if resp.hovered() {
                    painter.circle_stroke(
                        pt,
                        hit_r + 1.5,
                        egui::Stroke::new(1.5_f32, egui::Color32::from_rgba_unmultiplied(255, 225, 140, 180)),
                    );
                }
                if resp.on_hover_text(tip).clicked() {
                    state.selected_node = node_ref;
                    state.right_tab = PactRightTab::Editor;
                    state.status_msg = None;
                }
            }

            // 3. Top-Left Title Badge
            painter.text(
                egui::pos2(rect.left() + 14.0, rect.top() + 16.0),
                egui::Align2::LEFT_TOP,
                "🐾 契約天命盤",
                egui::FontId::proportional(15.0),
                EMBER_GOLD,
            );
            painter.text(
                egui::pos2(rect.left() + 14.0, rect.top() + 36.0),
                egui::Align2::LEFT_TOP,
                "點擊中央契靈或任意節點覆蓋命運",
                egui::FontId::proportional(10.5),
                TEXT_MUTED,
            );

            // 4. Top-Right "安裝限制" HUD (matching in-game screenshot!)
            let hud_w = 152.0_f32;
            let hud_h = 84.0_f32;
            let hud_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - hud_w - 10.0, rect.top() + 10.0),
                egui::vec2(hud_w, hud_h),
            );
            painter.rect(
                hud_rect,
                egui::Rounding::same(6.0),
                egui::Color32::from_rgba_unmultiplied(12, 18, 30, 215),
                egui::Stroke::new(1.0_f32, STEEL_BORDER),
            );
            painter.text(
                egui::pos2(hud_rect.right() - 8.0, hud_rect.top() + 8.0),
                egui::Align2::RIGHT_TOP,
                "安裝限制",
                egui::FontId::proportional(11.0),
                TEXT_MUTED,
            );
            let lim = &eval.limits;
            let micro_col = if lim.used_micro > lim.max_micro {
                RED_DOWN
            } else if lim.used_micro == lim.max_micro {
                EMBER_ORANGE
            } else {
                TEXT_LIGHT
            };
            let med_col = if lim.used_medium > lim.max_medium {
                RED_DOWN
            } else if lim.used_medium == lim.max_medium {
                EMBER_ORANGE
            } else {
                TEXT_LIGHT
            };
            painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.top() + 26.0),
                egui::Align2::LEFT_TOP,
                "小型命運",
                egui::FontId::proportional(11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 26.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.used_micro, lim.max_micro),
                egui::FontId::proportional(12.5),
                micro_col,
            );
            painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.top() + 45.0),
                egui::Align2::LEFT_TOP,
                "中型命運",
                egui::FontId::proportional(11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 45.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.used_medium, lim.max_medium),
                egui::FontId::proportional(12.5),
                med_col,
            );
            painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.top() + 64.0),
                egui::Align2::LEFT_TOP,
                "未定擴充",
                egui::FontId::proportional(11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 64.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.total_expanded_slots, lim.max_expanded_slots),
                egui::FontId::proportional(12.5),
                RARITY_PRECIOUS,
            );

            // 5. Bottom-Right Quick Buttons (總覽 / 重置命運 — matching in-game bottom-right!)
            let btn_area = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 108.0, rect.bottom() - 68.0),
                egui::vec2(98.0, 58.0),
            );
            let mut btn_ui = ui.new_child(egui::UiBuilder::new().max_rect(btn_area));
            btn_ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if ui
                    .add_sized(
                        [96.0, 24.0],
                        egui::Button::new(
                            egui::RichText::new("📋 總覽").color(TEXT_LIGHT).size(11.5),
                        )
                        .fill(if state.right_tab == PactRightTab::Overview {
                            EMBER_ORANGE
                        } else {
                            BG_INNER_CARD
                        }),
                    )
                    .clicked()
                {
                    state.right_tab = PactRightTab::Overview;
                }
                if ui
                    .add_sized(
                        [96.0, 24.0],
                        egui::Button::new(
                            egui::RichText::new("↺ 重置命運").color(TEXT_LIGHT).size(11.5),
                        )
                        .fill(BG_INNER_CARD),
                    )
                    .clicked()
                {
                    board.reset_all();
                    state.status_msg = Some(("已重置所有命運覆蓋與未定宿命展開".into(), false));
                    changed = true;
                }
            });
        });

    changed
}

#[allow(clippy::too_many_arguments)]
fn draw_round_node(
    ui: &egui::Ui,
    painter: &egui::Painter,
    icon_cache: &mut IconCache,
    center: egui::Pos2,
    radius: f32,
    icon_url: &str,
    fallback_text: &str,
    border_col: egui::Color32,
    selected: bool,
    fill_col: egui::Color32,
) {
    if selected {
        painter.circle_filled(center, radius + 5.0, EMBER_GOLD.gamma_multiply(0.24));
    }
    painter.circle_filled(center, radius, fill_col);

    if !icon_url.is_empty() {
        if let Some(tex) = icon_cache.get_or_request(ui.ctx(), icon_url) {
            let img_r = radius * 0.86;
            let img_rect = egui::Rect::from_center_size(center, egui::vec2(img_r * 2.0, img_r * 2.0));
            painter.image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                fallback_text.chars().take(2).collect::<String>(),
                egui::FontId::proportional((radius * 0.72).clamp(9.0, 13.0)),
                TEXT_LIGHT,
            );
        }
    } else {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            fallback_text.chars().take(2).collect::<String>(),
            egui::FontId::proportional((radius * 0.72).clamp(9.0, 13.0)),
            TEXT_MUTED,
        );
    }

    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(if selected { 2.4_f32 } else { 1.6_f32 }, border_col),
    );
}

fn render_right_panel(
    ui: &mut egui::Ui,
    board: &mut PactBoard,
    state: &mut PactUiState,
    eval: &crate::pacts::PactBoardEval,
    icon_cache: &mut IconCache,
    right_w: f32,
    total_h: f32,
) -> bool {
    let mut changed = false;

    egui::Frame::none()
        .fill(BG_PANEL_DARK)
        .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            let inner_w = (right_w - 22.0).max(240.0);
            ui.set_min_height((total_h - 22.0).max(460.0));
            ui.set_max_width(inner_w);

            // Top tab bar: Editor / Overview
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(state.right_tab == PactRightTab::Editor, "⚙ 節點與契靈編輯")
                    .clicked()
                {
                    state.right_tab = PactRightTab::Editor;
                }
                if ui
                    .selectable_label(
                        state.right_tab == PactRightTab::Overview,
                        format!("📋 契約總覽 ({})", eval.effects.iter().filter(|e| e.active).count()),
                    )
                    .clicked()
                {
                    state.right_tab = PactRightTab::Overview;
                }
            });
            ui.separator();

            if let Some((msg, is_err)) = &state.status_msg {
                ui.colored_label(if *is_err { RED_DOWN } else { GREEN_UP }, msg);
                ui.add_space(4.0);
            }

            egui::ScrollArea::vertical()
                .id_salt("pact_right_panel_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(inner_w - 6.0);
                    match state.right_tab {
                        PactRightTab::Editor => {
                            if render_editor_tab(ui, board, state, eval, icon_cache, inner_w - 8.0) {
                                changed = true;
                            }
                        }
                        PactRightTab::Overview => {
                            render_overview_tab(ui, eval);
                        }
                    }
                });
        });

    changed
}

fn render_editor_tab(
    ui: &mut egui::Ui,
    board: &mut PactBoard,
    state: &mut PactUiState,
    eval: &crate::pacts::PactBoardEval,
    icon_cache: &mut IconCache,
    inner_w: f32,
) -> bool {
    let mut changed = false;
    let s_idx = state.selected_sector();

    // 1. Sector Switcher (① 左上 / ② 右上 / ③ 正下)
    ui.horizontal_wrapped(|ui| {
        let labels = ["① 左上扇區", "② 右上扇區", "③ 正下扇區"];
        for (i, lbl) in labels.iter().enumerate() {
            if ui.selectable_label(s_idx == i, *lbl).clicked() {
                state.selected_node = PactNodeRef::Core(i);
            }
        }
    });
    ui.add_space(6.0);

    // 2. Pactspirit Picker Card (with IN-DROPDOWN search!)
    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width((inner_w - 16.0).max(200.0));
            let cur_pact = board.sectors[s_idx].pact_def();
            let cur_label = cur_pact
                .map(|p| format!("[{}] {} ({})", p.rarity, p.name, p.category))
                .unwrap_or_else(|| "（未選擇契靈 — 點擊展開搜尋）".to_string());

            ui.horizontal(|ui| {
                if let Some(p) = cur_pact {
                    if let Some(tex) = icon_cache.get_or_request(ui.ctx(), p.portrait_url) {
                        ui.image(egui::load::SizedTexture::new(tex.id(), egui::vec2(32.0, 32.0)));
                    }
                }
                ui.vertical(|ui| {
                    ui.colored_label(EMBER_GOLD, egui::RichText::new("契靈選擇 (109 戰鬥契靈)").strong());
                    egui::ComboBox::from_id_salt(("pact_picker_combo", s_idx))
                        .width((inner_w - 72.0).max(150.0))
                        .selected_text(cur_label)
                        .show_ui(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.pact_search)
                                        .hint_text("🔍 搜尋契靈名／類型／效果...")
                                        .desired_width(180.0),
                                );
                                if !state.pact_search.is_empty() && ui.small_button("✖").clicked() {
                                    state.pact_search.clear();
                                }
                            });
                            ui.separator();
                            if ui
                                .selectable_label(board.sectors[s_idx].pact_slug.is_none(), "（卸下契靈）")
                                .clicked()
                            {
                                board.sectors[s_idx].set_pact(None);
                                changed = true;
                            }
                            let q = state.pact_search.trim().to_lowercase();
                            for p in PACTSPIRIT_DEFS {
                                if !q.is_empty()
                                    && !p.name.to_lowercase().contains(&q)
                                    && !p.category.to_lowercase().contains(&q)
                                    && !p.rarity.to_lowercase().contains(&q)
                                    && !p.overview.to_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let sel = board.sectors[s_idx].pact_slug.as_deref() == Some(p.slug);
                                let text = format!("[{}] {} · {} ({})", p.rarity, p.name, p.category, p.overview);
                                if ui.selectable_label(sel, text).clicked() {
                                    board.sectors[s_idx].set_pact(Some(p.slug.to_string()));
                                    changed = true;
                                }
                            }
                        });
                });
            });

            if let Some(p) = board.sectors[s_idx].pact_def() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("契靈等級:");
                    for lv in 1u8..=6 {
                        if ui
                            .selectable_label(board.sectors[s_idx].level == lv, format!("Lv.{}", lv))
                            .clicked()
                        {
                            board.sectors[s_idx].level = lv;
                            changed = true;
                        }
                    }
                });
                ui.colored_label(TEXT_MUTED, format!("定位：{}", p.overview));
            }
        });

    ui.add_space(8.0);

    // 3. Selected Node Inspector
    match state.selected_node {
        PactNodeRef::Core(s) => {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(200.0));
                    if let Some(p) = board.sectors[s].pact_def() {
                        let lv = board.sectors[s].level.clamp(1, 6);
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new(format!("⭐ 核心大節點：{} (Lv.{})", p.core_name, lv)).strong(),
                        );
                        ui.add_space(4.0);
                        ui.colored_label(TEXT_LIGHT, p.core_levels[(lv - 1) as usize]);
                        ui.add_space(6.0);
                        ui.weak("提示：核心節點不可被命運覆蓋。點擊星盤上的小型／中型節點即可覆蓋命運，或點擊紫色「未定宿命」展開額外子槽位。");
                    } else {
                        ui.weak("請先在上方選擇一隻戰鬥契靈，或直接點擊星盤節點配置命運。");
                    }
                });
        }
        PactNodeRef::Ring(s, r_idx) => {
            let is_med = is_ring_slot_medium(r_idx);
            let branch = r_idx / 3 + 1;
            let step = r_idx % 3 + 1;
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, if is_med { RARITY_PRECIOUS } else { ARCANE_CYAN }))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(200.0));
                    ui.colored_label(
                        if is_med { RARITY_PRECIOUS } else { ARCANE_CYAN },
                        egui::RichText::new(format!(
                            "分支 {} · 第 {} 格（{}節點）",
                            branch,
                            step,
                            if is_med { "中型" } else { "小型" }
                        ))
                        .strong(),
                    );
                    ui.add_space(4.0);

                    // Show default pactspirit talent
                    if let Some(p) = board.sectors[s].pact_def() {
                        let rdef = ring_node_def_for(p, r_idx);
                        let is_overridden = board.sectors[s].ring_overrides[r_idx].is_some();
                        ui.colored_label(
                            TEXT_MUTED,
                            format!(
                                "默認契靈天賦{}：{} — {}",
                                if is_overridden { "（已被覆蓋）" } else { "（生效中）" },
                                rdef.name,
                                rdef.affix_text
                            ),
                        );
                    }
                    ui.add_space(6.0);

                    let cur_id = board.sectors[s].ring_overrides[r_idx].clone();
                    if let Some(new_sel) = render_destiny_dropdown(
                        ui,
                        ("ring_destiny_combo", s, r_idx),
                        is_med,
                        cur_id.as_deref(),
                        state,
                        inner_w - 22.0,
                    ) {
                        match board.try_set_ring_destiny(s, r_idx, new_sel) {
                            Ok(()) => {
                                state.status_msg = None;
                                changed = true;
                            }
                            Err(e) => {
                                state.status_msg = Some((e, true));
                            }
                        }
                    }

                    if let Some(d) = board.sectors[s].ring_overrides[r_idx]
                        .as_deref()
                        .and_then(find_destiny)
                    {
                        ui.add_space(6.0);
                        ui.colored_label(EMBER_GOLD, format!("已覆蓋：{}", d.name));
                        ui.colored_label(TEXT_LIGHT, d.affix_text);
                        if let Some(&st) = eval.dual_status_by_node.get(&(s, r_idx, false)) {
                            render_dual_badge(ui, st);
                        }
                        ui.add_space(6.0);
                        if ui.button("↩ 恢復默認契靈天賦").clicked() {
                            let _ = board.try_set_ring_destiny(s, r_idx, None);
                            state.status_msg = None;
                            changed = true;
                        }
                    }
                });
        }
        PactNodeRef::UndeterminedRoot(s) => {
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.2_f32, RARITY_PRECIOUS))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(200.0));
                    ui.colored_label(
                        RARITY_PRECIOUS,
                        egui::RichText::new("🌀 未定宿命（擴充命運槽位）").strong(),
                    );
                    ui.weak("未展開時提供默認：+6% 傷害 / +6% 召喚物傷害。\n展開後最多可擴充 5 個小型或中型子槽位，並同步提高全局 9小/4中 上限！");
                    ui.add_space(6.0);

                    // Quick layout presets (from 91TOB)
                    ui.weak("快速配置版型:");
                    ui.horizontal_wrapped(|ui| {
                        let presets: &[(&str, &[UndeterminedChildKind])] = &[
                            ("收合", &[]),
                            ("2小", &[UndeterminedChildKind::Micro, UndeterminedChildKind::Micro]),
                            ("3小", &[UndeterminedChildKind::Micro; 3]),
                            ("2小+1中", &[UndeterminedChildKind::Micro, UndeterminedChildKind::Micro, UndeterminedChildKind::Medium]),
                            ("1小+2中", &[UndeterminedChildKind::Micro, UndeterminedChildKind::Medium, UndeterminedChildKind::Medium]),
                            ("3中", &[UndeterminedChildKind::Medium; 3]),
                            ("5小", &[UndeterminedChildKind::Micro; 5]),
                            ("3小+2中", &[UndeterminedChildKind::Micro, UndeterminedChildKind::Micro, UndeterminedChildKind::Micro, UndeterminedChildKind::Medium, UndeterminedChildKind::Medium]),
                        ];
                        for (lbl, layout) in presets {
                            if ui.small_button(*lbl).clicked() {
                                board.sectors[s].apply_undetermined_layout(layout);
                                changed = true;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    let cur_len = board.sectors[s].undetermined_children.len();
                    ui.horizontal_wrapped(|ui| {
                        let can_add = cur_len < MAX_UNDETERMINED_CHILD_SLOTS;
                        if ui
                            .add_enabled(can_add, egui::Button::new("＋ 小型子槽"))
                            .clicked()
                        {
                            board.sectors[s].add_undetermined_child(UndeterminedChildKind::Micro);
                            changed = true;
                        }
                        if ui
                            .add_enabled(can_add, egui::Button::new("＋ 中型子槽"))
                            .clicked()
                        {
                            board.sectors[s].add_undetermined_child(UndeterminedChildKind::Medium);
                            changed = true;
                        }
                    });

                    ui.add_space(6.0);
                    let mut remove_idx: Option<usize> = None;
                    let mut toggle_kind: Option<(usize, UndeterminedChildKind)> = None;
                    for (c_idx, ch) in board.sectors[s].undetermined_children.iter().enumerate() {
                        let d_name = ch
                            .destiny_id
                            .as_deref()
                            .and_then(find_destiny)
                            .map(|d| d.name)
                            .unwrap_or("（空槽）");
                        ui.horizontal(|ui| {
                            if ui
                                .small_button(format!("#{} {}", c_idx + 1, ch.kind.label_zh()))
                                .on_hover_text("點擊編輯此子槽位命運")
                                .clicked()
                            {
                                state.selected_node = PactNodeRef::UndeterminedChild(s, c_idx);
                            }
                            if ui.small_button("換小/中").clicked() {
                                let next_k = if ch.kind.is_medium() {
                                    UndeterminedChildKind::Micro
                                } else {
                                    UndeterminedChildKind::Medium
                                };
                                toggle_kind = Some((c_idx, next_k));
                            }
                            if ui.small_button("✖").clicked() {
                                remove_idx = Some(c_idx);
                            }
                            ui.add(egui::Label::new(egui::RichText::new(d_name).color(TEXT_MUTED)).truncate());
                        });
                    }
                    if let Some((idx, nk)) = toggle_kind {
                        board.sectors[s].set_undetermined_child_kind(idx, nk);
                        changed = true;
                    }
                    if let Some(idx) = remove_idx {
                        board.sectors[s].remove_undetermined_child(idx);
                        changed = true;
                    }
                });
        }
        PactNodeRef::UndeterminedChild(s, c_idx) => {
            if c_idx >= board.sectors[s].undetermined_children.len() {
                state.selected_node = PactNodeRef::UndeterminedRoot(s);
            } else {
                let kind = board.sectors[s].undetermined_children[c_idx].kind;
                let is_med = kind.is_medium();
                egui::Frame::none()
                    .fill(BG_INNER_CARD)
                    .stroke(egui::Stroke::new(1.2_f32, RARITY_PRECIOUS))
                    .rounding(egui::Rounding::same(6.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width((inner_w - 16.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                RARITY_PRECIOUS,
                                egui::RichText::new(format!("🌀 未定擴充 #{} ({})", c_idx + 1, kind.label_zh())).strong(),
                            );
                            if ui.small_button("← 返回未定設定").clicked() {
                                state.selected_node = PactNodeRef::UndeterminedRoot(s);
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.weak("槽位類型:");
                            if ui.selectable_label(!is_med, "小型").clicked() && is_med {
                                board.sectors[s].set_undetermined_child_kind(c_idx, UndeterminedChildKind::Micro);
                                changed = true;
                            }
                            if ui.selectable_label(is_med, "中型").clicked() && !is_med {
                                board.sectors[s].set_undetermined_child_kind(c_idx, UndeterminedChildKind::Medium);
                                changed = true;
                            }
                        });
                        ui.add_space(6.0);

                        let cur_id = board.sectors[s].undetermined_children[c_idx].destiny_id.clone();
                        let cur_is_med = board.sectors[s].undetermined_children[c_idx].kind.is_medium();
                        if let Some(new_sel) = render_destiny_dropdown(
                            ui,
                            ("undet_child_combo", s, c_idx),
                            cur_is_med,
                            cur_id.as_deref(),
                            state,
                            inner_w - 22.0,
                        ) {
                            match board.try_set_undetermined_child_destiny(s, c_idx, new_sel) {
                                Ok(()) => {
                                    state.status_msg = None;
                                    changed = true;
                                }
                                Err(e) => {
                                    state.status_msg = Some((e, true));
                                }
                            }
                        }

                        if let Some(d) = board.sectors[s].undetermined_children[c_idx]
                            .destiny_id
                            .as_deref()
                            .and_then(find_destiny)
                        {
                            ui.add_space(6.0);
                            ui.colored_label(EMBER_GOLD, format!("已安裝：{}", d.name));
                            ui.colored_label(TEXT_LIGHT, d.affix_text);
                            if let Some(&st) = eval.dual_status_by_node.get(&(s, c_idx, true)) {
                                render_dual_badge(ui, st);
                            }
                            ui.add_space(6.0);
                            if ui.button("✖ 清空此擴充槽位").clicked() {
                                let _ = board.try_set_undetermined_child_destiny(s, c_idx, None);
                                changed = true;
                            }
                        }
                    });
            }
        }
    }

    changed
}

/// 下拉式命運選擇器（搜尋框與分類篩選直接內嵌在下拉選單內！）
/// 回傳 `Some(Option<String>)` 表示使用者有做出新選擇（`Some(None)` 代表清空）
fn render_destiny_dropdown(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    is_medium_slot: bool,
    current_id: Option<&str>,
    state: &mut PactUiState,
    combo_w: f32,
) -> Option<Option<String>> {
    let mut picked: Option<Option<String>> = None;
    let cur_label = current_id
        .and_then(find_destiny)
        .map(|d| format!("[{}] {}", d.destiny_type.label_zh(), d.name))
        .unwrap_or_else(|| {
            if is_medium_slot {
                "（選擇中型宿命／天命／雙生天命...）".into()
            } else {
                "（選擇小型宿命...）".into()
            }
        });

    ui.weak(if is_medium_slot {
        "覆蓋中型命運（中型宿命 / 天命 / 雙生天命）:"
    } else {
        "覆蓋小型命運（小型宿命）:"
    });

    egui::ComboBox::from_id_salt(id_salt)
        .width(combo_w.max(180.0))
        .selected_text(cur_label)
        .show_ui(ui, |ui| {
            // In-dropdown search bar
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.destiny_search)
                        .hint_text("🔍 搜尋命運名稱或詞條...")
                        .desired_width(180.0),
                );
                if !state.destiny_search.is_empty() && ui.small_button("✖").clicked() {
                    state.destiny_search.clear();
                }
            });
            if is_medium_slot {
                ui.horizontal_wrapped(|ui| {
                    for (idx, lbl) in ["全部", "中型宿命", "天命", "雙生天命"].iter().enumerate() {
                        if ui.selectable_label(state.destiny_type_filter == idx, *lbl).clicked() {
                            state.destiny_type_filter = idx;
                        }
                    }
                });
            }
            ui.separator();

            if ui
                .selectable_label(current_id.is_none(), "↩ （無覆蓋／恢復默認）")
                .clicked()
            {
                picked = Some(None);
            }

            let q = state.destiny_search.trim().to_lowercase();
            for d in DESTINY_DEFS {
                let type_ok = if is_medium_slot {
                    match state.destiny_type_filter {
                        1 => d.destiny_type == DestinyType::MediumFate,
                        2 => d.destiny_type == DestinyType::Kismet,
                        3 => d.destiny_type == DestinyType::DualKismet,
                        _ => matches!(
                            d.destiny_type,
                            DestinyType::MediumFate | DestinyType::Kismet | DestinyType::DualKismet
                        ),
                    }
                } else {
                    d.destiny_type == DestinyType::MicroFate
                };
                if !type_ok {
                    continue;
                }
                if !q.is_empty()
                    && !d.name.to_lowercase().contains(&q)
                    && !d.affix_text.to_lowercase().contains(&q)
                    && !d.category.to_lowercase().contains(&q)
                {
                    continue;
                }
                let one_line = d.affix_text.replace('\n', " / ");
                let short_eff: String = one_line.chars().take(36).collect();
                let lbl = format!("[{}] {} — {}", d.destiny_type.label_zh(), d.name, short_eff);
                if ui.selectable_label(current_id == Some(d.id), lbl).clicked() {
                    picked = Some(Some(d.id.to_string()));
                }
            }
        });

    picked
}

fn render_dual_badge(ui: &mut egui::Ui, st: DualKismetStatus) {
    match st {
        DualKismetStatus::ActivePaired => {
            ui.colored_label(GREEN_UP, "✅ 雙生天命已成對啟動（全盤共計生效 1 次）");
        }
        DualKismetStatus::Unpaired => {
            ui.colored_label(
                egui::Color32::from_rgb(245, 195, 65),
                "⚠ 雙生天命尚未配對：需在天命盤安裝 2 個同名雙生天命才會生效",
            );
        }
        DualKismetStatus::OverLimit => {
            ui.colored_label(RED_DOWN, "⛔ 超出雙生天命上限（最多 2 個），此格未生效");
        }
        DualKismetStatus::NotDual => {}
    }
}

fn render_overview_tab(ui: &mut egui::Ui, eval: &crate::pacts::PactBoardEval) {
    let lim = &eval.limits;
    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.colored_label(EMBER_GOLD, egui::RichText::new("📊 安裝限制與擴充狀態").strong());
            ui.label(format!(
                "小型命運：{}/{}（基礎 9 + 未定擴充 {}）",
                lim.used_micro, lim.max_micro, lim.expanded_micro
            ));
            ui.label(format!(
                "中型命運：{}/{}（基礎 4 + 未定擴充 {}）",
                lim.used_medium, lim.max_medium, lim.expanded_medium
            ));
        });

    if !eval.warnings.is_empty() {
        ui.add_space(6.0);
        for w in &eval.warnings {
            ui.colored_label(egui::Color32::from_rgb(245, 195, 65), format!("⚠ {}", w));
        }
    }

    ui.add_space(8.0);
    if eval.effects.is_empty() {
        ui.weak("尚未選擇契靈或安裝命運。請先在左側星盤點擊契靈頭像開始配置。");
        return;
    }

    for eff in &eval.effects {
        let col = if !eff.active {
            TEXT_MUTED
        } else if eff.is_overridden {
            RARITY_PRECIOUS
        } else {
            ARCANE_CYAN
        };
        let prefix = if !eff.active {
            "⛔ [未生效] "
        } else if eff.is_overridden {
            "✦ "
        } else {
            "• "
        };
        ui.colored_label(col, egui::RichText::new(format!("{}{}", prefix, eff.title)).strong());
        ui.colored_label(if eff.active { TEXT_LIGHT } else { TEXT_MUTED }, &eff.raw_text);
        ui.add_space(4.0);
    }
}
