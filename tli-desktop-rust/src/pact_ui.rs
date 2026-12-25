use crate::assets::IconCache;
use crate::pacts::{
    evaluate_pact_board, find_destiny, is_ring_slot_medium, ring_node_def_for, DualKismetStatus,
    PactBoard, PactEffectInactiveReason, PactNodeRef, UndeterminedChildKind,
    MAX_UNDETERMINED_CHILD_SLOTS,
};
use crate::tlidb_pacts::{
    DestinyType, DESTINY_DEFS, PACTSPIRIT_DEFS, UNDETERMINED_FATE_DEFAULT_AFFIX,
    UNDETERMINED_FATE_ICON_URL,
};
use crate::ui_widgets::{
    scaled_font, scaled_size, ui_font_scale, ARCANE_BLUE, ARCANE_CYAN, BG_INNER_CARD,
    BG_PANEL_DARK, BRONZE_BORDER, EMBER_GOLD, EMBER_ORANGE, GREEN_UP, RARITY_LEGENDARY,
    RARITY_PRECIOUS, RARITY_RARE, RED_DOWN, STEEL_BORDER, STEEL_DARK, TEXT_LIGHT, TEXT_MUTED,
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
    /// 是否開啟「契靈圖鑑選擇彈窗」
    pub pact_modal_open: bool,
    pub pact_modal_sector: usize,
    pub pact_search: String,
    pub pact_rarity_filter: usize, // 0=全部, 1=傳奇, 2=稀有, 3=魔法
    pub pact_cat_filter: String,   // "全部" or category tag
    pub destiny_search: String,
    pub destiny_type_filter: usize, // 0=全部, 1=中型宿命, 2=天命, 3=雙生天命
    pub destiny_tag_filter: String, // "全部" or 雙生天命細分標籤
    pub status_msg: Option<(String, bool)>,
}

impl Default for PactUiState {
    fn default() -> Self {
        Self {
            selected_node: PactNodeRef::Core(0),
            right_tab: PactRightTab::Editor,
            pact_modal_open: false,
            pact_modal_sector: 0,
            pact_search: String::new(),
            pact_rarity_filter: 0,
            pact_cat_filter: "全部".to_string(),
            destiny_search: String::new(),
            destiny_type_filter: 0,
            destiny_tag_filter: "全部".to_string(),
            status_msg: None,
        }
    }
}

const DUAL_KISMET_FILTER_TAGS: &[&str] = &[
    "全部",
    "增傷/轉傷",
    "攻擊/投射",
    "近戰/連攜",
    "法術/迸發",
    "持續/異常",
    "詛咒/惡兆",
    "召喚/魔靈",
    "光環/貫注",
    "防禦/抗性",
    "偏斜/機動",
    "技能/觸發",
];

/// 依據雙生天命詞條內容產生多維度分類標籤，方便玩家快速篩選與辨識用途。
fn dual_kismet_tags(d: &crate::tlidb_pacts::DestinyDef) -> Vec<&'static str> {
    let txt = d.affix_text;
    let mut tags: Vec<&'static str> = Vec::new();
    let push_uniq = |tags: &mut Vec<&'static str>, tag: &'static str| {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    };

    if txt.contains("附加") && txt.contains("傷害的")
        || txt.contains("額外+") && txt.contains("傷害")
        || txt.contains("額外傷害提高")
        || txt.contains("真實傷害")
        || txt.contains("耀陽")
        || txt.contains("全部技能等級")
        || txt.contains("暴擊")
    {
        push_uniq(&mut tags, "增傷/轉傷");
    }
    if txt.contains("投射物") || txt.contains("幻影") || txt.contains("影襲") {
        push_uniq(&mut tags, "攻擊/投射");
    }
    if txt.contains("近戰") || txt.contains("連攜") || txt.contains("連携") || txt.contains("破擊") || txt.contains("雙持") {
        push_uniq(&mut tags, "近戰/連攜");
    }
    if txt.contains("法術") || txt.contains("迸發") || txt.contains("糾纏") {
        push_uniq(&mut tags, "法術/迸發");
    }
    if txt.contains("持續傷害") || txt.contains("異常") || txt.contains("點燃") || txt.contains("麻痺") || txt.contains("凋零") || txt.contains("創傷") || txt.contains("冰結") || txt.contains("收割") {
        push_uniq(&mut tags, "持續/異常");
    }
    if txt.contains("詛咒") || txt.contains("惡兆") || txt.contains("控制類") || txt.contains("邪惡侵蝕") {
        push_uniq(&mut tags, "詛咒/惡兆");
    }
    if txt.contains("魔靈") || txt.contains("智械") {
        push_uniq(&mut tags, "召喚/魔靈");
    }
    if txt.contains("光環") || txt.contains("貫注") || txt.contains("封印補償") {
        push_uniq(&mut tags, "光環/貫注");
    }
    if txt.contains("抗性") || txt.contains("防禦值") || txt.contains("護甲") || txt.contains("護盾") || txt.contains("格擋") || txt.contains("閃避") || txt.contains("生命") || txt.contains("受到的傷害") || txt.contains("免疫") || txt.contains("堅固") || txt.contains("強硬") || txt.contains("受傷緩冲") || txt.contains("受傷緩衝") || txt.contains("防護技能") || txt.contains("痛覺延遲") || txt.contains("寒冰盾") || txt.contains("虛無靈球") {
        push_uniq(&mut tags, "防禦/抗性");
    }
    if txt.contains("偏斜") || txt.contains("移動速度") || txt.contains("位移技能") || txt.contains("每移動") || txt.contains("靜止時") {
        push_uniq(&mut tags, "偏斜/機動");
    }
    if txt.contains("觸發") || txt.contains("戰吼") || txt.contains("靈藥") || txt.contains("解夢") || txt.contains("技能等級") || txt.contains("防護技能") {
        push_uniq(&mut tags, "技能/觸發");
    }
    if tags.is_empty() {
        tags.push("通用");
    }
    tags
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

    pub fn open_pact_modal(&mut self, sector_idx: usize) {
        self.pact_modal_sector = sector_idx.min(2);
        self.selected_node = PactNodeRef::Core(self.pact_modal_sector);
        self.pact_modal_open = true;
    }
}

/// 遊戲內三扇區星盤的精確幾何座標（純函式，可供回歸測試驗證任意 51 個節點零重疊！）
#[derive(Debug, Clone)]
pub struct SectorGeometry {
    pub avatar: (egui::Pos2, f32),
    pub core: (egui::Pos2, f32),
    pub undet_root: (egui::Pos2, f32),
    /// 9 個環節點座標與半徑（對應 91TOB ring_slot_order：0,1,2 / 3,4,5 / 6,7,8）
    pub rings: [(egui::Pos2, f32); 9],
    /// 未定宿命展開的子槽位座標與半徑（0..=5 個，位於專屬內中弧帶，絕不與外環重疊）
    pub undet_children: Vec<(egui::Pos2, f32)>,
}

/// 三個扇區的基準角度（螢幕座標：-90° 為正上、+90° 為正下）：
/// 0=左上(-150°), 1=右上(-30°), 2=正下(+90°)
pub const SECTOR_BASE_DEGS: [f32; 3] = [-150.0, -30.0, 90.0];

pub fn compute_sector_geometry(
    center: egui::Pos2,
    radius_max: f32,
    sector_idx: usize,
    child_kinds: &[UndeterminedChildKind],
) -> SectorGeometry {
    let base = SECTOR_BASE_DEGS[sector_idx.min(2)];
    let polar = |r_frac: f32, deg_off: f32| -> egui::Pos2 {
        let rad = (base + deg_off).to_radians();
        egui::pos2(
            center.x + radius_max * r_frac * rad.cos(),
            center.y + radius_max * r_frac * rad.sin(),
        )
    };

    let sz_avatar = (radius_max * 0.080).clamp(15.0, 23.0);
    let sz_core = (radius_max * 0.074).clamp(14.5, 21.5);
    let sz_undet = (radius_max * 0.054).clamp(11.0, 16.0);
    let sz_med = (radius_max * 0.056).clamp(11.5, 16.5);
    let sz_small = (radius_max * 0.044).clamp(9.0, 13.0);
    let sz_child_med = (radius_max * 0.050).clamp(10.5, 15.0);
    let sz_child_small = (radius_max * 0.042).clamp(8.8, 12.5);

    // 遊戲內環形外框佈局：
    // - 內圈：核心 (-10°) 與 未定宿命 (+18°)
    // - 外環 9 節點沿 100° 大拱弧平均分佈（3 個中節點位於 -38°, 0°, +38° 頂點）
    // - 中間 r=0.67 留白專屬給「未定宿命」展開的 1~5 個子槽位（-26°..+26°）
    let ring_specs: [(f32, f32, bool); 9] = [
        // Branch 0 (逆時針翼): 小 -> 小 -> 中
        (0.68, -46.0, false),
        (0.83, -50.0, false),
        (0.94, -38.0, true),
        // Branch 1 (外頂拱): 小 -> 小 -> 中（中位於正外頂點 0°）
        (0.92, -20.0, false),
        (0.92, 20.0, false),
        (0.96, 0.0, true),
        // Branch 2 (順時針翼): 小 -> 小 -> 中
        (0.68, 46.0, false),
        (0.83, 50.0, false),
        (0.94, 38.0, true),
    ];

    let rings = std::array::from_fn(|i| {
        let (rf, deg, is_med) = ring_specs[i];
        (polar(rf, deg), if is_med { sz_med } else { sz_small })
    });

    let n = child_kinds.len().min(MAX_UNDETERMINED_CHILD_SLOTS);
    let mut undet_children = Vec::with_capacity(n);
    for (c, kind) in child_kinds.iter().take(n).enumerate() {
        let deg = if n == 1 {
            0.0_f32
        } else {
            let span = match n {
                2 => 22.0_f32,
                3 => 36.0_f32,
                4 => 46.0_f32,
                _ => 54.0_f32, // 5 slots: -27°, -13.5°, 0°, +13.5°, +27°
            };
            -span * 0.5 + span * (c as f32 / (n - 1) as f32)
        };
        // Slight outward arch so it hugs the inner pocket gracefully just like the in-game screenshot
        let arch_bump = (1.0 - (deg / 30.0).powi(2)).max(0.0) * 0.03;
        let r_frac = 0.67 + arch_bump;
        let nr = if kind.is_medium() {
            sz_child_med
        } else {
            sz_child_small
        };
        undet_children.push((polar(r_frac, deg), nr));
    }

    SectorGeometry {
        avatar: (polar(0.165, 0.0), sz_avatar),
        core: (polar(0.41, -10.0), sz_core),
        undet_root: (polar(0.43, 18.0), sz_undet),
        rings,
        undet_children,
    }
}

/// 渲染滿版「🐾 契靈天命」遊戲內三扇區星盤編輯器 ＋ 契靈圖片快選彈窗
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

    // ── 契靈圖鑑選擇彈窗（帶分類標籤快選、圖片卡片、Lv.1~6 等級選擇） ──
    if state.pact_modal_open && render_pact_picker_modal(ui.ctx(), board, state, icon_cache) {
        changed = true;
    }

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

            let center = egui::pos2(rect.center().x, rect.center().y + 4.0);
            let radius_max = (rect.width().min(rect.height()) * 0.455).clamp(165.0, 320.0);

            // 1. Celestial deep-blue background & orbital rings
            for &(frac, alpha) in &[(1.02_f32, 18u8), (0.76, 22), (0.48, 28), (0.24, 34)] {
                painter.circle_filled(
                    center,
                    radius_max * frac,
                    egui::Color32::from_rgba_unmultiplied(36, 86, 168, alpha),
                );
            }
            for &frac in &[0.36_f32, 0.67, 0.94] {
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

            // 2. Central Dark Triangle Emblem
            let tri_r = (radius_max * 0.245).clamp(42.0, 72.0);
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
                tri_pts,
                egui::Color32::from_rgba_unmultiplied(8, 12, 22, 235),
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(76, 130, 200)),
            ));
            painter.circle_stroke(
                center,
                tri_r * 0.56,
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(56, 120, 196)),
            );

            let line_bright = egui::Color32::from_rgba_unmultiplied(235, 244, 255, 210);
            let line_dim = egui::Color32::from_rgba_unmultiplied(115, 145, 190, 100);
            let line_purple = egui::Color32::from_rgba_unmultiplied(195, 135, 255, 230);

            // Precompute geometry for all 3 sectors
            let geoms: [SectorGeometry; 3] = std::array::from_fn(|s_idx| {
                let sec = &board.sectors[s_idx];
                let kinds: Vec<UndeterminedChildKind> = if sec.undetermined_enabled {
                    sec.undetermined_children.iter().map(|c| c.kind).collect()
                } else {
                    Vec::new()
                };
                compute_sector_geometry(center, radius_max, s_idx, &kinds)
            });

            // Pass A: Connecting lines (matching the in-game continuous U-arch + inner purple chain!)
            for (s_idx, sec) in board.sectors.iter().enumerate() {
                let g = &geoms[s_idx];
                let has_pact = sec.pact_def().is_some();
                let stroke = egui::Stroke::new(2.2_f32, if has_pact { line_bright } else { line_dim });

                // Central Avatar -> Core & Core <-> Undetermined Root
                painter.line_segment([g.avatar.0, g.core.0], stroke);
                painter.line_segment(
                    [g.core.0, g.undet_root.0],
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

                // Outer glowing arch connecting the 9 ring nodes smoothly (matching in-game screenshot!)
                // Core -> ring[0] -> ring[1] -> ring[2] -> ring[3] -> ring[5] -> ring[4] -> ring[8] -> ring[7] -> ring[6] -> UndeterminedRoot
                let arch_edges: [(egui::Pos2, egui::Pos2); 10] = [
                    (g.core.0, g.rings[0].0),
                    (g.rings[0].0, g.rings[1].0),
                    (g.rings[1].0, g.rings[2].0),
                    (g.rings[2].0, g.rings[3].0),
                    (g.rings[3].0, g.rings[5].0),
                    (g.rings[5].0, g.rings[4].0),
                    (g.rings[4].0, g.rings[8].0),
                    (g.rings[8].0, g.rings[7].0),
                    (g.rings[7].0, g.rings[6].0),
                    (g.rings[6].0, g.undet_root.0),
                ];
                for (a, b) in arch_edges {
                    painter.line_segment([a, b], stroke);
                }

                // Undetermined Fate expanded child chain in the dedicated inner-middle arc!
                if sec.undetermined_enabled && !g.undet_children.is_empty() {
                    let p_stroke = egui::Stroke::new(2.4_f32, line_purple);
                    // Connect from UndeterminedRoot to the rightmost (closest) child, then chain across the inner arc
                    let mut prev = g.undet_root.0;
                    for &(pt, _) in g.undet_children.iter().rev() {
                        painter.line_segment([prev, pt], p_stroke);
                        prev = pt;
                    }
                }
            }

            // Pass B: Draw all nodes & collect click hitboxes
            let mut clickable_nodes: Vec<(PactNodeRef, egui::Pos2, f32, String, bool)> = Vec::new();
            for (s_idx, sec) in board.sectors.iter().enumerate() {
                let g = &geoms[s_idx];
                let pact_opt = sec.pact_def();
                let sec_selected = state.selected_sector() == s_idx;

                // B1. Central Triangle Avatar (clicking opens the Pactspirit Picker Modal!)
                let (p_avatar, sz_avatar) = g.avatar;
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
                if let Some(pact) = pact_opt {
                    let badge_pos = egui::pos2(p_avatar.x - sz_avatar * 0.72, p_avatar.y - sz_avatar * 0.72);
                    painter.circle_filled(badge_pos, 8.5, egui::Color32::from_rgb(26, 20, 12));
                    painter.circle_stroke(badge_pos, 8.5, egui::Stroke::new(1.2_f32, EMBER_GOLD));
                    painter.text(
                        badge_pos,
                        egui::Align2::CENTER_CENTER,
                        format!("{}", sec.level.clamp(1, 6)),
                        scaled_font(ui, 10.0),
                        EMBER_GOLD,
                    );
                    painter.text(
                        egui::pos2(p_avatar.x, p_avatar.y + sz_avatar + 8.0),
                        egui::Align2::CENTER_CENTER,
                        pact.name,
                        scaled_font(ui, 10.0),
                        TEXT_LIGHT,
                    );
                } else {
                    painter.text(
                        egui::pos2(p_avatar.x, p_avatar.y + sz_avatar + 8.0),
                        egui::Align2::CENTER_CENTER,
                        format!("契靈 {}", s_idx + 1),
                        scaled_font(ui, 9.5),
                        TEXT_MUTED,
                    );
                }
                let tip_av = pact_opt
                    .map(|p| {
                        format!(
                            "【{}】Lv.{} ({}·{})\n{}\n點擊開啟契靈圖鑑選擇彈窗",
                            p.name,
                            sec.level.clamp(1, 6),
                            p.rarity,
                            p.category,
                            p.overview
                        )
                    })
                    .unwrap_or_else(|| format!("扇區 {}：點擊開啟契靈圖鑑選擇彈窗", s_idx + 1));
                clickable_nodes.push((PactNodeRef::Core(s_idx), p_avatar, sz_avatar + 3.0, tip_av, true));

                // B2. Core Large Node
                let (p_core, sz_core) = g.core;
                draw_round_node(
                    ui,
                    &painter,
                    icon_cache,
                    p_core,
                    sz_core,
                    pact_opt.map(|p| p.core_icon_url).unwrap_or(""),
                    "核",
                    if avatar_selected {
                        EMBER_GOLD
                    } else if pact_opt.is_some() {
                        EMBER_ORANGE
                    } else {
                        STEEL_DARK
                    },
                    avatar_selected,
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
                    .unwrap_or_else(|| "核心天賦節點（點擊開啟契靈選擇）".into());
                clickable_nodes.push((PactNodeRef::Core(s_idx), p_core, sz_core + 3.0, tip_core, false));

                // B3. Undetermined Fate Root Node
                let (p_undet, sz_undet) = g.undet_root;
                let undet_sel = state.selected_node == PactNodeRef::UndeterminedRoot(s_idx);
                draw_round_node(
                    ui,
                    &painter,
                    icon_cache,
                    p_undet,
                    sz_undet,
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
                    sz_undet + 2.5,
                    tip_undet,
                    false,
                ));

                // B4. 9 Outer Arch Ring Nodes
                for r_idx in 0..9 {
                    let is_med = is_ring_slot_medium(r_idx);
                    let (pt, nr) = g.rings[r_idx];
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
                    clickable_nodes.push((node_ref, pt, nr + 2.5, tip, false));
                }

                // B5. Undetermined Fate Expanded Child Nodes (dedicated inner-middle arc — zero overlap!)
                if sec.undetermined_enabled {
                    for (c, &(pt, nr)) in g.undet_children.iter().enumerate() {
                        let ch = &sec.undetermined_children[c];
                        let is_med = ch.kind.is_medium();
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
                        clickable_nodes.push((node_ref, pt, nr + 2.5, tip, false));
                    }
                }
            }

            // Pass C: Interactive click & hover handling
            for (node_ref, pt, hit_r, tip, opens_modal) in clickable_nodes {
                let hit_rect = egui::Rect::from_center_size(pt, egui::vec2(hit_r * 2.0, hit_r * 2.0));
                let resp = ui.interact(
                    hit_rect,
                    ui.make_persistent_id(("pact_node_v2", format!("{:?}_{}", node_ref, opens_modal))),
                    egui::Sense::click(),
                );
                if resp.hovered() {
                    painter.circle_stroke(
                        pt,
                        hit_r + 1.5,
                        egui::Stroke::new(
                            1.5_f32,
                            egui::Color32::from_rgba_unmultiplied(255, 225, 140, 185),
                        ),
                    );
                }
                if resp.on_hover_text(tip).clicked() {
                    state.selected_node = node_ref;
                    state.right_tab = PactRightTab::Editor;
                    state.status_msg = None;
                    if opens_modal {
                        if let PactNodeRef::Core(s) = node_ref {
                            state.open_pact_modal(s);
                        }
                    }
                }
            }

            // 3. Top-Left Title Badge
            painter.text(
                egui::pos2(rect.left() + 14.0, rect.top() + 16.0),
                egui::Align2::LEFT_TOP,
                "🐾 契約天命盤",
                scaled_font(ui, 15.0),
                EMBER_GOLD,
            );
            painter.text(
                egui::pos2(rect.left() + 14.0, rect.top() + 36.0),
                egui::Align2::LEFT_TOP,
                "點擊中央契靈開啟圖鑑彈窗 · 點擊節點覆蓋命運",
                scaled_font(ui, 10.5),
                TEXT_MUTED,
            );

            // 4. Top-Right "安裝限制" HUD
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
                scaled_font(ui, 11.0),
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
                scaled_font(ui, 11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 26.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.used_micro, lim.max_micro),
                scaled_font(ui, 12.5),
                micro_col,
            );
            painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.top() + 45.0),
                egui::Align2::LEFT_TOP,
                "中型命運",
                scaled_font(ui, 11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 45.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.used_medium, lim.max_medium),
                scaled_font(ui, 12.5),
                med_col,
            );
            painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.top() + 64.0),
                egui::Align2::LEFT_TOP,
                "未定擴充",
                scaled_font(ui, 11.5),
                TEXT_MUTED,
            );
            painter.text(
                egui::pos2(hud_rect.right() - 10.0, hud_rect.top() + 64.0),
                egui::Align2::RIGHT_TOP,
                format!("{}/{}", lim.total_expanded_slots, lim.max_expanded_slots),
                scaled_font(ui, 12.5),
                RARITY_PRECIOUS,
            );

            // 5. Bottom-Right Quick Buttons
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
                            egui::RichText::new("📋 總覽").color(TEXT_LIGHT).size(scaled_size(ui, 11.5)),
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
                            egui::RichText::new("↺ 重置命運").color(TEXT_LIGHT).size(scaled_size(ui, 11.5)),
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

/// 🐾 契靈圖鑑選擇彈窗（分類標籤快選 + 稀有度快選 + 真實頭像圖片卡片 + Lv.1~6 等級選擇）
fn render_pact_picker_modal(
    ctx: &egui::Context,
    board: &mut PactBoard,
    state: &mut PactUiState,
    icon_cache: &mut IconCache,
) -> bool {
    let mut changed = false;
    let mut close = false;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.pact_modal_open = false;
        return false;
    }

    let screen = ctx.screen_rect();
    // Translucent click-outside backdrop
    egui::Area::new(egui::Id::new("pact_picker_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                egui::Rounding::ZERO,
                egui::Color32::from_rgba_unmultiplied(6, 9, 15, 175),
            );
            if resp.clicked() {
                close = true;
            }
        });

    let win_w = 920.0_f32.min((screen.width() - 60.0).max(620.0));
    let win_h = 680.0_f32.min((screen.height() - 60.0).max(460.0));

    egui::Window::new("🐾 契靈圖鑑與等級選擇（點擊外部或 Esc 關閉）")
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .fixed_size([win_w, win_h])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let s_idx = state.pact_modal_sector.min(2);
            let fs = ui_font_scale(ui);
            let inner_w = (win_w - 24.0).max(580.0);

            // ── Row 1: 獨立 3 欄等寬「目標扇區」分頁 Tab Bar（絕不跟按鈕混排！）──
            let tab_gap = 8.0_f32;
            let tab_w = ((inner_w - tab_gap * 2.0) / 3.0).max(160.0);
            let tab_h = (44.0 * fs).clamp(42.0, 62.0);
            let sector_titles = ["① 左上扇區", "② 右上扇區", "③ 正下扇區"];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tab_gap;
                for (i, title) in sector_titles.iter().enumerate() {
                    let is_active = s_idx == i;
                    let (trect, tresp) =
                        ui.allocate_exact_size(egui::vec2(tab_w, tab_h), egui::Sense::click());
                    let hovered = tresp.hovered();
                    let fill = if is_active {
                        egui::Color32::from_rgb(30, 44, 68)
                    } else if hovered {
                        egui::Color32::from_rgb(22, 30, 46)
                    } else {
                        egui::Color32::from_rgb(16, 20, 30)
                    };
                    let stroke_col = if is_active {
                        EMBER_GOLD
                    } else if hovered {
                        ARCANE_CYAN
                    } else {
                        STEEL_DARK
                    };
                    ui.painter().rect(
                        trect,
                        egui::Rounding {
                            nw: 7.0,
                            ne: 7.0,
                            sw: 2.0,
                            se: 2.0,
                        },
                        fill,
                        egui::Stroke::new(if is_active { 1.8_f32 } else { 1.0_f32 }, stroke_col),
                    );
                    // Active bottom gold indicator bar
                    if is_active {
                        let bar = egui::Rect::from_min_max(
                            egui::pos2(trect.left() + 6.0, trect.bottom() - 3.0),
                            egui::pos2(trect.right() - 6.0, trect.bottom()),
                        );
                        ui.painter().rect_filled(bar, egui::Rounding::same(1.5), EMBER_GOLD);
                    }

                    let sub_text = board.sectors[i]
                        .pact_def()
                        .map(|p| format!("{} · Lv.{}", p.name, board.sectors[i].level.clamp(1, 6)))
                        .unwrap_or_else(|| "（尚未裝備契靈）".to_string());
                    ui.painter().text(
                        egui::pos2(trect.center().x, trect.top() + tab_h * 0.30),
                        egui::Align2::CENTER_CENTER,
                        *title,
                        scaled_font(ui, 11.5),
                        if is_active { EMBER_GOLD } else { TEXT_MUTED },
                    );
                    ui.painter().text(
                        egui::pos2(trect.center().x, trect.top() + tab_h * 0.70),
                        egui::Align2::CENTER_CENTER,
                        sub_text,
                        scaled_font(ui, 12.0),
                        if is_active { TEXT_LIGHT } else { TEXT_MUTED },
                    );

                    if tresp.clicked() {
                        state.pact_modal_sector = i;
                        state.selected_node = PactNodeRef::Core(i);
                    }
                }
            });

            ui.add_space(6.0);

            // ── Row 2: 當前扇區控制列（左：等級 Lv.1~6 與目前裝備資訊；右：獨立不換行操作按鈕）──
            let s_idx = state.pact_modal_sector.min(2);
            egui::Frame::none()
                .fill(BG_INNER_CARD)
                .stroke(egui::Stroke::new(1.0_f32, BRONZE_BORDER))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 20.0).max(540.0));
                    ui.horizontal(|ui| {
                        // Left side: Level selector
                        ui.colored_label(ARCANE_CYAN, egui::RichText::new("等級:").strong());
                        for lv in 1u8..=6 {
                            if ui
                                .selectable_label(
                                    board.sectors[s_idx].level == lv,
                                    format!("Lv.{}", lv),
                                )
                                .clicked()
                            {
                                board.sectors[s_idx].level = lv;
                                changed = true;
                            }
                        }

                        // Right side: scaled non-wrapping action buttons (絕不與長摘要搶空間)
                        let btn_w = (96.0 * fs).ceil();
                        let btn_h = (24.0 * fs).ceil();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_sized(
                                    [btn_w, btn_h],
                                    egui::Button::new(
                                        egui::RichText::new("✔ 完成關閉").color(TEXT_LIGHT),
                                    )
                                    .fill(egui::Color32::from_rgb(30, 58, 84)),
                                )
                                .clicked()
                            {
                                close = true;
                            }
                            if board.sectors[s_idx].pact_slug.is_some()
                                && ui
                                    .add_sized(
                                        [btn_w, btn_h],
                                        egui::Button::new(
                                            egui::RichText::new("✖ 卸下契靈").color(RED_DOWN),
                                        ),
                                    )
                                    .clicked()
                            {
                                board.sectors[s_idx].set_pact(None);
                                changed = true;
                            }
                        });
                    });
                    // Sub-line: current equipped summary (獨立一行避免大字體時擠壓按鈕)
                    let info_text = if let Some(p) = board.sectors[s_idx].pact_def() {
                        format!("當前裝備：{}（{} · {}）", p.name, p.rarity, p.category)
                    } else {
                        "當前裝備：尚未裝備契靈".to_string()
                    };
                    ui.colored_label(
                        EMBER_GOLD,
                        egui::RichText::new(info_text).size(scaled_size(ui, 12.0)).strong(),
                    );
                });

            ui.add_space(6.0);

            // Row 3: Quick-Filter Tags (Rarity + Category + Search)
            ui.horizontal_wrapped(|ui| {
                ui.weak("稀有度:");
                for (r_idx, r_lbl) in ["全部", "傳奇", "稀有", "魔法"].iter().enumerate() {
                    if ui
                        .selectable_label(state.pact_rarity_filter == r_idx, *r_lbl)
                        .clicked()
                    {
                        state.pact_rarity_filter = r_idx;
                    }
                }
                ui.separator();
                ui.label("🔍");
                ui.add(
                    egui::TextEdit::singleline(&mut state.pact_search)
                        .hint_text("搜尋名稱／效果／核心天賦...")
                        .desired_width(210.0),
                );
                if !state.pact_search.is_empty() && ui.small_button("清除").clicked() {
                    state.pact_search.clear();
                }
            });

            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak("類型快選:");
                let cat_tags = [
                    "全部", "攻擊", "法術", "持續", "召喚", "生存", "火焰", "冰冷", "閃電", "腐蝕", "其他",
                ];
                for tag in cat_tags {
                    if ui
                        .selectable_label(state.pact_cat_filter == tag, tag)
                        .clicked()
                    {
                        state.pact_cat_filter = tag.to_string();
                    }
                }
            });

            ui.separator();

            // Filtered Pactspirit List
            let q = state.pact_search.trim().to_lowercase();
            let filtered: Vec<_> = PACTSPIRIT_DEFS
                .iter()
                .filter(|p| {
                    let rarity_ok = match state.pact_rarity_filter {
                        1 => p.rarity == "傳奇",
                        2 => p.rarity == "稀有",
                        3 => p.rarity == "魔法",
                        _ => true,
                    };
                    if !rarity_ok {
                        return false;
                    }
                    let cat_ok = match state.pact_cat_filter.as_str() {
                        "全部" => true,
                        "其他" => !matches!(
                            p.category,
                            "攻擊" | "法術" | "持續" | "召喚" | "生存" | "火焰" | "冰冷" | "閃電" | "腐蝕"
                        ),
                        tag => p.category == tag,
                    };
                    if !cat_ok {
                        return false;
                    }
                    if !q.is_empty() {
                        return p.name.to_lowercase().contains(&q)
                            || p.overview.to_lowercase().contains(&q)
                            || p.category.to_lowercase().contains(&q)
                            || p.core_name.to_lowercase().contains(&q)
                            || p.core_levels[5].to_lowercase().contains(&q);
                    }
                    true
                })
                .collect();

            ui.weak(format!("符合條件：{} / {} 隻戰鬥契靈（懸停卡片可預覽 Lv.6 核心天賦）", filtered.len(), PACTSPIRIT_DEFS.len()));
            ui.add_space(4.0);

            // Row 4: Visual Image Card Grid
            let grid_h = (ui.available_height() - 4.0).max(200.0);
            let cols = ((win_w - 40.0) / 172.0).floor().clamp(3.0, 5.0) as usize;
            let card_w = ((win_w - 48.0 - (cols as f32 - 1.0) * 8.0) / cols as f32).max(148.0);
            let card_h = (132.0 * fs).clamp(128.0, 178.0);
            let cur_slug = board.sectors[s_idx].pact_slug.clone();

            egui::ScrollArea::vertical()
                .id_salt("pact_picker_card_grid_scroll")
                .max_height(grid_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut picked_slug: Option<String> = None;
                    for chunk in filtered.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for p in chunk {
                                let is_equipped = cur_slug.as_deref() == Some(p.slug);
                                let rarity_col = match p.rarity {
                                    "傳奇" => RARITY_LEGENDARY,
                                    "稀有" => RARITY_PRECIOUS,
                                    _ => ARCANE_BLUE,
                                };
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(card_w, card_h),
                                    egui::Sense::click(),
                                );
                                let hovered = resp.hovered();
                                let border = if is_equipped {
                                    EMBER_GOLD
                                } else if hovered {
                                    ARCANE_CYAN
                                } else {
                                    rarity_col.gamma_multiply(0.75)
                                };
                                let fill = if is_equipped {
                                    egui::Color32::from_rgb(38, 30, 18)
                                } else if hovered {
                                    egui::Color32::from_rgb(24, 34, 52)
                                } else {
                                    BG_INNER_CARD
                                };
                                ui.painter().rect(
                                    rect,
                                    egui::Rounding::same(7.0),
                                    fill,
                                    egui::Stroke::new(if is_equipped || hovered { 2.0_f32 } else { 1.1_f32 }, border),
                                );

                                // Portrait image
                                let img_center = egui::pos2(rect.center().x, rect.top() + 36.0);
                                let img_r = 26.0_f32;
                                ui.painter().circle_filled(
                                    img_center,
                                    img_r + 2.0,
                                    egui::Color32::from_rgb(14, 18, 28),
                                );
                                if let Some(tex) = icon_cache.get_or_request(ui.ctx(), p.portrait_url) {
                                    let img_rect = egui::Rect::from_center_size(
                                        img_center,
                                        egui::vec2(img_r * 2.0, img_r * 2.0),
                                    );
                                    ui.painter().image(
                                        tex.id(),
                                        img_rect,
                                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                        egui::Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().text(
                                        img_center,
                                        egui::Align2::CENTER_CENTER,
                                        p.name.chars().take(2).collect::<String>(),
                                        scaled_font(ui, 12.0),
                                        TEXT_LIGHT,
                                    );
                                }
                                ui.painter().circle_stroke(
                                    img_center,
                                    img_r + 2.0,
                                    egui::Stroke::new(1.5_f32, rarity_col),
                                );

                                // Equipped badge top-right
                                if is_equipped {
                                    ui.painter().text(
                                        egui::pos2(rect.right() - 6.0, rect.top() + 6.0),
                                        egui::Align2::RIGHT_TOP,
                                        "✔ 已裝備",
                                        scaled_font(ui, 10.0),
                                        EMBER_GOLD,
                                    );
                                }
                                // Category tag top-left
                                ui.painter().text(
                                    egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
                                    egui::Align2::LEFT_TOP,
                                    p.category,
                                    scaled_font(ui, 10.0),
                                    rarity_col,
                                );

                                // Name & Overview (裁切於卡片範圍內並依字體倍率動態決定字數上限，絕不溢出邊框)
                                let card_painter = ui.painter().with_clip_rect(rect.shrink(4.0));
                                card_painter.text(
                                    egui::pos2(rect.center().x, rect.top() + 72.0 + (fs - 1.0) * 14.0),
                                    egui::Align2::CENTER_CENTER,
                                    p.name,
                                    scaled_font(ui, 12.5),
                                    if is_equipped { EMBER_GOLD } else { TEXT_LIGHT },
                                );
                                let ov_font_px = scaled_size(ui, 10.0);
                                let max_ov_chars = ((card_w - 16.0) / ov_font_px).floor().clamp(6.0, 15.0) as usize;
                                let ov_count = p.overview.chars().count();
                                let short_ov: String = if ov_count > max_ov_chars {
                                    let mut s: String = p.overview.chars().take(max_ov_chars.saturating_sub(1)).collect();
                                    s.push('…');
                                    s
                                } else {
                                    p.overview.to_string()
                                };
                                card_painter.text(
                                    egui::pos2(rect.center().x, rect.top() + 94.0 + (fs - 1.0) * 28.0),
                                    egui::Align2::CENTER_CENTER,
                                    short_ov,
                                    scaled_font(ui, 10.0),
                                    TEXT_MUTED,
                                );
                                card_painter.text(
                                    egui::pos2(rect.center().x, rect.bottom() - (13.0 * fs).clamp(12.0, 18.0)),
                                    egui::Align2::CENTER_CENTER,
                                    format!("核心：{}", p.core_name),
                                    scaled_font(ui, 10.0),
                                    RARITY_RARE,
                                );

                                let tip = format!(
                                    "【{}】{} · {}\n定位：{}\n\n⭐ 核心天賦（{} Lv.6）：\n{}",
                                    p.name,
                                    p.rarity,
                                    p.category,
                                    p.overview,
                                    p.core_name,
                                    p.core_levels[5]
                                );
                                if resp.on_hover_text(tip).clicked() {
                                    picked_slug = Some(p.slug.to_string());
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                    if let Some(slug) = picked_slug {
                        board.sectors[s_idx].set_pact(Some(slug));
                        changed = true;
                    }
                });
        });

    if close {
        state.pact_modal_open = false;
    }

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
        painter.circle_filled(center, radius + 4.5, EMBER_GOLD.gamma_multiply(0.24));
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
                egui::FontId::proportional((radius * 0.72).clamp(8.5, 12.5)),
                TEXT_LIGHT,
            );
        }
    } else {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            fallback_text.chars().take(2).collect::<String>(),
            egui::FontId::proportional((radius * 0.72).clamp(8.5, 12.5)),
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

    // 1. Sector Switcher
    ui.horizontal_wrapped(|ui| {
        let labels = ["① 左上扇區", "② 右上扇區", "③ 正下扇區"];
        for (i, lbl) in labels.iter().enumerate() {
            if ui.selectable_label(s_idx == i, *lbl).clicked() {
                state.selected_node = PactNodeRef::Core(i);
            }
        }
    });
    ui.add_space(6.0);

    // 2. Pactspirit Summary Card + Modal Trigger Button
    egui::Frame::none()
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(1.0_f32, STEEL_DARK))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_width((inner_w - 16.0).max(200.0));
            let cur_pact = board.sectors[s_idx].pact_def();

            ui.horizontal(|ui| {
                if let Some(p) = cur_pact {
                    if let Some(tex) = icon_cache.get_or_request(ui.ctx(), p.portrait_url) {
                        ui.image(egui::load::SizedTexture::new(tex.id(), egui::vec2(42.0, 42.0)));
                    }
                    ui.vertical(|ui| {
                        ui.colored_label(
                            EMBER_GOLD,
                            egui::RichText::new(format!("{} (Lv.{})", p.name, board.sectors[s_idx].level))
                                .strong(),
                        );
                        ui.colored_label(TEXT_MUTED, format!("{} · {}", p.rarity, p.category));
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.colored_label(TEXT_MUTED, "尚未選擇契靈");
                        ui.weak("點擊下方開啟圖片圖鑑快選");
                    });
                }
            });

            ui.add_space(6.0);
            let open_btn = egui::Button::new(
                egui::RichText::new("🖼 開啟契靈圖鑑選擇（彈窗快選）")
                    .color(TEXT_LIGHT)
                    .strong(),
            )
            .fill(egui::Color32::from_rgb(30, 56, 86))
            .stroke(egui::Stroke::new(1.2_f32, ARCANE_CYAN));
            if ui.add_sized([(inner_w - 24.0).max(180.0), 28.0], open_btn).clicked() {
                state.open_pact_modal(s_idx);
            }

            if let Some(p) = board.sectors[s_idx].pact_def() {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.weak("等級:");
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
                        ui.weak("提示：點擊星盤上的小型／中型節點即可覆蓋命運，或點擊紫色「未定宿命」展開額外子槽位。");
                    } else {
                        ui.weak("請點擊星盤中央契靈頭像或上方「開啟契靈圖鑑選擇」按鈕挑選契靈。");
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

/// 下拉式命運選擇器（使用 CloseOnClickOutside 避免點擊搜尋框或分類標籤時收起，並以雙行卡片排版顯示完整詞條）
fn render_destiny_dropdown(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    is_medium_slot: bool,
    current_id: Option<&str>,
    state: &mut PactUiState,
    combo_w: f32,
) -> Option<Option<String>> {
    let mut picked: Option<Option<String>> = None;
    let btn_w = combo_w.max(200.0);
    let popup_w = combo_w.clamp(380.0, 480.0);
    let popup_id = ui.make_persistent_id(("destiny_dropdown_popup", id_salt));

    let cur_label = current_id
        .and_then(find_destiny)
        .map(|d| {
            let clean_name = d
                .name
                .strip_prefix("雙生天命：")
                .or_else(|| d.name.strip_prefix("天命："))
                .unwrap_or(d.name);
            format!("[{}] {}", d.destiny_type.label_zh(), clean_name)
        })
        .unwrap_or_else(|| {
            if is_medium_slot {
                "選擇中型宿命 / 天命 / 雙生天命...".into()
            } else {
                "選擇小型宿命...".into()
            }
        });

    ui.colored_label(
        TEXT_MUTED,
        egui::RichText::new(if is_medium_slot {
            "覆蓋中型命運（中型宿命 / 天命 / 雙生天命）："
        } else {
            "覆蓋小型命運（小型宿命）："
        })
        .size(scaled_size(ui, 11.2)),
    );

    let is_open = ui.memory(|mem| mem.is_popup_open(popup_id));
    let arrow = if is_open { "▲" } else { "▼" };
    let btn_resp = ui.add(
        egui::Button::new(
            egui::RichText::new(format!("{}  {}", cur_label, arrow))
                .color(if current_id.is_some() { EMBER_GOLD } else { TEXT_LIGHT })
                .size(scaled_size(ui, 11.8)),
        )
        .fill(BG_INNER_CARD)
        .stroke(egui::Stroke::new(
            1.0_f32,
            if is_open { EMBER_ORANGE } else { STEEL_BORDER },
        ))
        .rounding(egui::Rounding::same(5.0))
        .min_size(egui::vec2(btn_w, 28.0))
        .truncate(),
    );
    if btn_resp.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(popup_id));
    }

    let mut close_now = false;
    egui::popup_below_widget(
        ui,
        popup_id,
        &btn_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(popup_w);
            ui.set_max_width(popup_w + 40.0);

            // 頂部固定搜尋列（點擊輸入框不會關閉選單）
            ui.horizontal(|ui| {
                let clear_reserve = if state.destiny_search.is_empty() { 8.0 } else { 52.0 };
                let te_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.destiny_search)
                        .id_source(popup_id.with("search_input"))
                        .hint_text("🔍 搜尋命運名稱或詞條關鍵字...")
                        .desired_width((popup_w - clear_reserve).max(200.0)),
                );
                if btn_resp.clicked() {
                    te_resp.request_focus();
                }
                if !state.destiny_search.is_empty()
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("清除")
                                    .color(TEXT_LIGHT)
                                    .size(scaled_size(ui, 10.8)),
                            )
                            .fill(STEEL_DARK)
                            .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER)),
                        )
                        .clicked()
                {
                    state.destiny_search.clear();
                }
            });

            // 先篩選清單以顯示筆數
            let q = state.destiny_search.trim().to_lowercase();
            let active_tag = state.destiny_tag_filter.as_str();
            let use_dual_tags = is_medium_slot && state.destiny_type_filter == 3;
            let filtered: Vec<_> = DESTINY_DEFS
                .iter()
                .filter(|d| {
                    let type_ok = if is_medium_slot {
                        match state.destiny_type_filter {
                            1 => d.destiny_type == DestinyType::MediumFate,
                            2 => d.destiny_type == DestinyType::Kismet,
                            3 => d.destiny_type == DestinyType::DualKismet,
                            _ => matches!(
                                d.destiny_type,
                                DestinyType::MediumFate
                                    | DestinyType::Kismet
                                    | DestinyType::DualKismet
                            ),
                        }
                    } else {
                        d.destiny_type == DestinyType::MicroFate
                    };
                    if !type_ok {
                        return false;
                    }
                    let tags = if d.destiny_type == DestinyType::DualKismet {
                        dual_kismet_tags(d)
                    } else {
                        Vec::new()
                    };
                    if use_dual_tags && active_tag != "全部" && !tags.contains(&active_tag) {
                        return false;
                    }
                    if !q.is_empty()
                        && !d.name.to_lowercase().contains(&q)
                        && !d.affix_text.to_lowercase().contains(&q)
                        && !d.category.to_lowercase().contains(&q)
                        && !tags.iter().any(|t| t.to_lowercase().contains(&q))
                    {
                        return false;
                    }
                    true
                })
                .collect();

            if is_medium_slot {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                    for (idx, lbl) in ["全部", "中型宿命", "天命", "雙生天命"].iter().enumerate() {
                        let active = state.destiny_type_filter == idx;
                        let chip = egui::Button::new(
                            egui::RichText::new(*lbl)
                                .color(if active { egui::Color32::WHITE } else { TEXT_LIGHT })
                                .strong()
                                .size(scaled_size(ui, 11.0)),
                        )
                        .fill(if active { EMBER_ORANGE } else { STEEL_DARK })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if active { EMBER_GOLD } else { STEEL_BORDER },
                        ))
                        .rounding(egui::Rounding::same(4.0));
                        if ui.add(chip).clicked() {
                            state.destiny_type_filter = idx;
                            if idx != 3 {
                                state.destiny_tag_filter = "全部".to_string();
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.colored_label(
                            TEXT_MUTED,
                            egui::RichText::new(format!("共 {} 筆", filtered.len()))
                                .size(scaled_size(ui, 10.6)),
                        );
                    });
                });

                // 雙生天命細分標籤篩選列（固定配色，不隨系統深淺模式偏移）
                if use_dual_tags {
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
                        for tag in DUAL_KISMET_FILTER_TAGS {
                            let active = state.destiny_tag_filter == *tag;
                            let chip = egui::Button::new(
                                egui::RichText::new(*tag)
                                    .color(if active { egui::Color32::WHITE } else { TEXT_MUTED })
                                    .size(scaled_size(ui, 10.2)),
                            )
                            .fill(if active {
                                egui::Color32::from_rgb(56, 110, 148)
                            } else {
                                BG_INNER_CARD
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if active { ARCANE_CYAN } else { STEEL_BORDER },
                            ))
                            .rounding(egui::Rounding::same(4.0));
                            if ui.add(chip).clicked() {
                                state.destiny_tag_filter = (*tag).to_string();
                            }
                        }
                    });
                }
            }

            ui.add_space(3.0);
            ui.separator();

            // 恢復默認按鈕
            let reset_active = current_id.is_none();
            let reset_resp = egui::Frame::none()
                .fill(if reset_active {
                    egui::Color32::from_rgb(138, 62, 24)
                } else {
                    STEEL_DARK
                })
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if reset_active { EMBER_ORANGE } else { STEEL_BORDER },
                ))
                .rounding(egui::Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.colored_label(
                        if reset_active { egui::Color32::WHITE } else { TEXT_LIGHT },
                        egui::RichText::new("↩  無覆蓋／恢復默認")
                            .strong()
                            .size(scaled_size(ui, 11.2)),
                    );
                })
                .response
                .interact(egui::Sense::click());
            if reset_resp.clicked() {
                picked = Some(None);
                close_now = true;
            }

            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt(popup_id.with("scroll"))
                .max_height(320.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.add_space(12.0);
                        ui.centered_and_justified(|ui| {
                            ui.colored_label(
                                TEXT_MUTED,
                                egui::RichText::new("找不到符合條件的命運，請調整關鍵字或分類")
                                    .size(scaled_size(ui, 11.2)),
                            );
                        });
                        ui.add_space(12.0);
                        return;
                    }

                    for d in &filtered {
                        let is_sel = current_id == Some(d.id);
                        let badge_col = match d.destiny_type {
                            DestinyType::MicroFate => ARCANE_CYAN,
                            DestinyType::MediumFate => RARITY_RARE,
                            DestinyType::Kismet => EMBER_GOLD,
                            DestinyType::DualKismet => RARITY_LEGENDARY,
                            DestinyType::UndeterminedFate => RARITY_PRECIOUS,
                        };
                        let clean_name = d
                            .name
                            .strip_prefix("雙生天命：")
                            .or_else(|| d.name.strip_prefix("天命："))
                            .unwrap_or(d.name);
                        let clean_affix = d.affix_text.replace('\n', " / ");

                        let row_resp = egui::Frame::none()
                            .fill(if is_sel {
                                egui::Color32::from_rgb(38, 52, 72)
                            } else {
                                BG_INNER_CARD
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if is_sel { EMBER_GOLD } else { STEEL_DARK },
                            ))
                            .rounding(egui::Rounding::same(5.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.colored_label(
                                        badge_col,
                                        egui::RichText::new(format!("[{}]", d.destiny_type.label_zh()))
                                            .strong()
                                            .size(scaled_size(ui, 10.6)),
                                    );
                                    ui.colored_label(
                                        if is_sel { EMBER_GOLD } else { TEXT_LIGHT },
                                        egui::RichText::new(clean_name)
                                            .strong()
                                            .size(scaled_size(ui, 11.6)),
                                    );
                                    if d.destiny_type == DestinyType::DualKismet {
                                        for tag in dual_kismet_tags(d).into_iter().take(3) {
                                            egui::Frame::none()
                                                .fill(egui::Color32::from_rgb(34, 46, 62))
                                                .stroke(egui::Stroke::new(1.0_f32, STEEL_BORDER))
                                                .rounding(egui::Rounding::same(3.0))
                                                .inner_margin(egui::Margin::symmetric(4.0, 1.0))
                                                .show(ui, |ui| {
                                                    ui.colored_label(
                                                        ARCANE_CYAN,
                                                        egui::RichText::new(tag)
                                                            .size(scaled_size(ui, 9.4)),
                                                    );
                                                });
                                        }
                                    }
                                    if is_sel {
                                        ui.colored_label(
                                            GREEN_UP,
                                            egui::RichText::new("✓ 已套用")
                                                .strong()
                                                .size(scaled_size(ui, 10.4)),
                                        );
                                    }
                                });
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(clean_affix)
                                            .color(TEXT_MUTED)
                                            .size(scaled_size(ui, 10.8)),
                                    )
                                    .wrap(),
                                );
                            })
                            .response
                            .interact(egui::Sense::click());

                        if row_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            ui.painter().rect_stroke(
                                row_resp.rect,
                                egui::Rounding::same(5.0),
                                egui::Stroke::new(1.2_f32, EMBER_ORANGE),
                            );
                        }
                        if row_resp.clicked() {
                            picked = Some(Some(d.id.to_string()));
                            close_now = true;
                        }
                        ui.add_space(3.0);
                    }
                });
        },
    );

    if close_now {
        ui.memory_mut(|mem| mem.close_popup());
    }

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
        ui.weak("尚未選擇契靈或安裝命運。請先在左側星盤點擊契靈頭像開啟圖鑑選擇。");
        return;
    }

    for eff in &eval.effects {
        let (col, prefix, body_col) = if !eff.active {
            match eff.inactive_reason {
                PactEffectInactiveReason::DualPairedSecond => {
                    (GREEN_UP, "🔗 [已配對·效果合併計入] ", TEXT_MUTED)
                }
                PactEffectInactiveReason::DualUnpaired => (
                    egui::Color32::from_rgb(245, 195, 65),
                    "⚠ [雙生未配對] ",
                    TEXT_MUTED,
                ),
                PactEffectInactiveReason::DualOverLimit => {
                    (RED_DOWN, "⛔ [雙生超上限] ", TEXT_MUTED)
                }
                PactEffectInactiveReason::SlotOverLimit => {
                    (RED_DOWN, "⛔ [槽位超限未生效] ", TEXT_MUTED)
                }
                PactEffectInactiveReason::None => (TEXT_MUTED, "⛔ [未生效] ", TEXT_MUTED),
            }
        } else if eff.dual_status == DualKismetStatus::ActivePaired {
            (GREEN_UP, "✦ [已配對 2/2] ", TEXT_LIGHT)
        } else if eff.is_overridden {
            (RARITY_PRECIOUS, "✦ ", TEXT_LIGHT)
        } else {
            (ARCANE_CYAN, "• ", TEXT_LIGHT)
        };
        ui.colored_label(
            col,
            egui::RichText::new(format!("{}{}", prefix, eff.title)).strong(),
        );
        ui.colored_label(body_col, &eff.raw_text);
        ui.add_space(4.0);
    }
}
