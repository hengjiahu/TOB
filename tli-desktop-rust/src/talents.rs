use crate::tlidb_talents::{
    find_core_talent, find_prism_area_affix, find_prism_base_affix, find_prism_gauge_affix,
    find_prism_item, find_talent_tree, TalentNodeDef, TalentNodeKind, TalentTreeDef,
    TLIDB_PRISM_AREA_AFFIXES, TLIDB_PRISM_BASE_AFFIXES, TLIDB_PRISM_GAUGE_AFFIXES,
    TLIDB_PRISM_ITEMS,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TOTAL_TALENT_POINTS: u32 = 115;
pub const GRID_COLS: u8 = 7;
pub const GRID_ROWS: u8 = 5;

pub fn coord_key(x: u8, y: u8) -> String {
    format!("{},{}", x, y)
}

pub fn parse_coord_key(k: &str) -> Option<(u8, u8)> {
    let mut parts = k.split(',');
    let x = parts.next()?.parse::<u8>().ok()?;
    let y = parts.next()?.parse::<u8>().ok()?;
    Some((x, y))
}

/// 7×5 網格中心點對稱座標（逆像映射公式）
pub fn reflect_pos(x: u8, y: u8) -> (u8, u8) {
    (GRID_COLS.saturating_sub(1).saturating_sub(x), GRID_ROWS.saturating_sub(1).saturating_sub(y))
}

/// 逆像僅可安裝於外圈節點（y == 0 || y == 4 || x <= 1 || x >= 5）
pub fn is_outer_ring(x: u8, y: u8) -> bool {
    y == 0 || y == 4 || x <= 1 || x >= 5
}

/// 以 (cx, cy) 為中心的 3×3 範圍（夾限於 0..7 × 0..5）
pub fn area_3x3(cx: u8, cy: u8) -> Vec<(u8, u8)> {
    let mut out = Vec::with_capacity(9);
    for dx in -1i16..=1 {
        for dy in -1i16..=1 {
            let nx = cx as i16 + dx;
            let ny = cy as i16 + dy;
            if (0..GRID_COLS as i16).contains(&nx) && (0..GRID_ROWS as i16).contains(&ny) {
                out.push((nx as u8, ny as u8));
            }
        }
    }
    out
}

/// 異度稜鏡影響範圍格子集合
pub fn prism_area_cells(px: u8, py: u8, area_affix_id: &str) -> Vec<(u8, u8)> {
    let Some(area) = find_prism_area_affix(area_affix_id) else {
        return vec![(px, py)];
    };
    let start_x = px as i16 - area.anchor_col as i16;
    let start_y = py as i16 - area.anchor_row as i16;
    let mut out = Vec::with_capacity((area.w as usize) * (area.h as usize));
    for dx in 0..area.w as i16 {
        for dy in 0..area.h as i16 {
            let nx = start_x + dx;
            let ny = start_y + dy;
            if (0..GRID_COLS as i16).contains(&nx) && (0..GRID_ROWS as i16).contains(&ny) {
                out.push((nx as u8, ny as u8));
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrismRarity {
    Rare,
    Legendary,
}

impl Default for PrismRarity {
    fn default() -> Self {
        PrismRarity::Rare
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismConfig {
    pub id: String,
    pub item_slug: String,
    #[serde(default)]
    pub rarity: PrismRarity,
    #[serde(default)]
    pub base_affix_id: String,
    #[serde(default)]
    pub area_affix_id: String,
    #[serde(default)]
    pub rare_gauge_affix_id: String,
    #[serde(default)]
    pub legendary_gauge_affix_id: Option<String>,
    /// 不替換原核心天賦時的代價（僅 replacement_core_talent 基底適用）：
    /// None = 替換原核心天賦；Some(0) = -5% 元素抗性；Some(1) = -30 全屬性；Some(2) = -8% 防禦值
    #[serde(default)]
    pub keep_original_core_penalty: Option<u8>,
}

impl PrismConfig {
    pub fn default_new(id: String) -> Self {
        let item_slug = TLIDB_PRISM_ITEMS
            .first()
            .map(|p| p.slug.to_string())
            .unwrap_or_default();
        let base_affix_id = TLIDB_PRISM_BASE_AFFIXES
            .iter()
            .find(|a| a.kind == "additional_effect")
            .map(|a| a.modifier_id.to_string())
            .unwrap_or_default();
        let area_affix_id = TLIDB_PRISM_AREA_AFFIXES
            .first()
            .map(|a| a.modifier_id.to_string())
            .unwrap_or_default();
        let rare_gauge_affix_id = TLIDB_PRISM_GAUGE_AFFIXES
            .iter()
            .find(|a| !a.is_legendary)
            .map(|a| a.modifier_id.to_string())
            .unwrap_or_default();
        Self {
            id,
            item_slug,
            rarity: PrismRarity::Rare,
            base_affix_id,
            area_affix_id,
            rare_gauge_affix_id,
            legendary_gauge_affix_id: None,
            keep_original_core_penalty: None,
        }
    }

    pub fn keep_original_penalty_text(idx: u8) -> &'static str {
        match idx {
            0 => "-5% 元素抗性",
            1 => "-30 全屬性",
            _ => "-8% 防禦值",
        }
    }

    /// 取得替換型核心天賦棱鏡對應的完整核心天賦名稱與效果（依火炬編年史 TLIDB）
    pub fn replacement_core_info(base_affix_id: &str) -> Option<(&'static str, &'static str)> {
        match base_affix_id {
            "1204210021" => Some(("一榮俱榮", "獲得 50% 火焰抗性的冰冷與閃電抗性")),
            "1204210031" => Some(("不動如山", "每隔 10 秒，獲得等同於護甲值 1.5% 的抵禦，抵扣 100% 受到的非真實傷害，再次獲得時刷新抵禦值；最大生命固定為 100，閃避值和最大護盾恆定為 0")),
            "1204210041" => Some(("所向披靡", "連攜技能的終結技處於連續攻擊狀態時，必定造成相當於最大連續攻擊計數的傷害")),
            "1204210051" => Some(("動若脫兔", "離開靜止狀態時，獲得 1 層增益，持續 2 秒，上限 5 層；每層額外 +14% 對近處敵人造成的傷害，+8% 攻擊速度")),
            "1204210061" => Some(("風捲殘雲", "核心遠距離直射投射物技能擊中時，100% 機率額外施放核心技能（環形發射，額外 -60% 傷害，間隔 0.03 秒；無法對哨衛、墜落和引導技能生效）")),
            "1204210081" => Some(("神機妙算", "每裝備一個主動激發技能，額外 +13% 法術傷害（疊乘）；每裝備一個主動詛咒技能，+6% 元素和腐蝕抗性穿透、+6% 護甲減傷穿透；每裝備一個主動防護技能，額外 +13% 最大魔力（疊乘）；每裝備一個主動位移技能，額外 +13% 施法速度（疊乘）")),
            "1204210091" => Some(("盛氣凌人", "附加主手武器傷害的 100% 至法術；附加主手武器暴擊值的 75% 至法術技能基礎暴擊值；額外 -99% 異常傷害")),
            "1204210111" => Some(("推波助瀾", "核心法術技能擊中時，有 50% 機率生成一道脈衝，造成 150% 擊中傷害的真實傷害（間隔 0.03 秒）")),
            "1204210121" => Some(("勢不可擋", "暴擊時，使敵人額外 -10% 護甲、-2% 元素抗性和腐蝕抗性，持續 8 秒，最多疊加 10 層")),
            "1204210131" => Some(("剛柔並濟", "如果最近未被擊中，+40% 受傷緩衝（被擊中時繼續生效 4 秒）；如果最近被擊中，每 0.5 秒獲得 1 層偏斜")),
            "1204210141" => Some(("萬夫之勇", "固定擁有 130 點戰意值")),
            "1204210151" => Some(("自欺欺人", "敵人每擁有一種控制類狀態，額外 +12% 對其造成的腐蝕傷害；施加的控制類狀態反射自身")),
            "1204210161" => Some(("變本加厲", "每點加劇值效果替換為：額外 0.1% - +3% 受到的持續傷害，每隔 1 秒刷新一次；受到傷害幸運加成對最大傷害加成與額外加成的 90% 同樣作用於持續傷害")),
            "1204210181" => Some(("三軍奪帥", "額外 -100% 堅韌祝福、靈動祝福、聚能祝福效果；獲得任意祝福時，周圍 10 米內的召喚物也獲得對應祝福，且祝福上限等同於你的三倍")),
            "1204210191" => Some(("生生不息", "每隔 1 秒，獲得等同於距離自身最近的魔靈 80% 的生長值；每擁有 10 點生長值，魔靈額外 +1% 傷害，自身額外 +0.1% 體型、+0.5% 技能範圍")),
            "1204210201" => Some(("妙手回春", "施放靈藥技能時，觸發妙手偶得；靈藥技能每秒獲得 1 充能進度")),
            "1204210211" => Some(("兵臨城下", "施放黑暗之門時向指定方向位移一段距離；黑暗之門 +3 充能點數上限、額外 +50% 冷卻恢復速度；若最近施放過黑暗之門，額外 +30% 召喚物傷害")),
            "1204210231" => Some(("運籌帷幄", "+1000 最大能量值")),
            "1204210241" => Some(("摧枯拉朽", "攻擊或法術擊敗敵人時 25% 機率爆炸，對半徑 6 米內敵人造成被擊敗敵人最大生命 250% 的真實傷害；額外 +30% 對勁敵造成的傷害")),
            "1204210261" => Some(("叱咤風雲", "每施放一個不同的戰吼，額外 +35% 攻擊傷害，持續 8 秒；額外 -99% 激發技能與防護技能效果")),
            "1204210271" => Some(("引火上身", "施加燒灼代替點燃；周圍 10 米內的敵人每有 1 層燒灼，-10% 火焰抗性")),
            "1204210281" => Some(("異想天開", "每擁有 +1% 超過 100% 的點燃機率，額外 +3% 點燃傷害（最多 +150%）；每擁有 +1% 超過 100% 的凋零機率，額外 +3% 凋零傷害（最多 +150%）")),
            _ => None,
        }
    }

    pub fn display_name(&self) -> String {
        find_prism_item(&self.item_slug)
            .map(|p| p.name.to_string())
            .unwrap_or_else(|| "異度稜鏡".to_string())
    }

    pub fn icon_url(&self) -> &'static str {
        if let Some(item) = find_prism_item(&self.item_slug) {
            match self.rarity {
                PrismRarity::Rare => item.rare_icon_url,
                PrismRarity::Legendary => item.icon_url,
            }
        } else {
            crate::tlidb_talents::PRISM_CATEGORY_ICON_URL
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InverseImageConfig {
    pub id: String,
    /// 小型天賦效果 (-100 ~ +200%)
    pub micro_effect_pct: i32,
    /// 中型天賦效果 (-100 ~ +100%)
    pub medium_effect_pct: i32,
    /// 傳奇中型天賦效果 (-100 ~ +50%)
    pub legendary_effect_pct: i32,
}

impl InverseImageConfig {
    pub fn default_new(id: String) -> Self {
        Self {
            id,
            micro_effect_pct: -100,
            medium_effect_pct: -100,
            legendary_effect_pct: -100,
        }
    }

    pub fn effect_pct_for(&self, kind: TalentNodeKind) -> i32 {
        match kind {
            TalentNodeKind::Micro => self.micro_effect_pct,
            TalentNodeKind::Medium => self.medium_effect_pct,
            TalentNodeKind::Legendary => self.legendary_effect_pct,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedPrism {
    pub slot_idx: usize,
    pub prism_id: String,
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedInverseImage {
    pub slot_idx: usize,
    pub inverse_id: String,
    pub x: u8,
    pub y: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TalentSlotState {
    #[serde(default)]
    pub tree_slug: Option<String>,
    #[serde(default)]
    pub allocated: BTreeMap<String, u8>,
    #[serde(default)]
    pub allocated_reflected: BTreeMap<String, u8>,
    #[serde(default)]
    pub core_12_id: Option<String>,
    #[serde(default)]
    pub core_24_id: Option<String>,
}

impl TalentSlotState {
    pub fn points_spent(&self) -> u32 {
        let a: u32 = self.allocated.values().map(|&v| v as u32).sum();
        let b: u32 = self.allocated_reflected.values().map(|&v| v as u32).sum();
        a + b
    }

    pub fn tree_def(&self) -> Option<&'static TalentTreeDef> {
        self.tree_slug.as_deref().and_then(find_talent_tree)
    }

    pub fn clear_points(&mut self) {
        self.allocated.clear();
        self.allocated_reflected.clear();
        self.core_12_id = None;
        self.core_24_id = None;
    }

    pub fn reset_tree(&mut self) {
        self.tree_slug = None;
        self.clear_points();
    }
}

/// 畫布上呈現的單一節點（可能是原始節點或逆像映射後的鏡像節點）
#[derive(Debug, Clone)]
pub struct ResolvedTalentNode {
    pub def: &'static TalentNodeDef,
    pub x: u8,
    pub y: u8,
    pub prereq: Option<(u8, u8)>,
    pub is_reflected: bool,
    pub reflected_effect_pct: Option<i32>,
    pub effective_max_points: u8,
    pub prism_bonus_affix: Option<String>,
}

/// 自動補滿前置連線時的單步加點計畫（亦用於懸停預覽高亮）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannedAllocStep {
    pub x: u8,
    pub y: u8,
    pub is_reflected: bool,
    pub from_points: u8,
    pub to_points: u8,
}

impl PlannedAllocStep {
    pub fn delta(&self) -> u8 {
        self.to_points.saturating_sub(self.from_points)
    }

    pub fn removed(&self) -> u8 {
        self.from_points.saturating_sub(self.to_points)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TalentBoard {
    #[serde(default)]
    pub slots: [TalentSlotState; 4],
    #[serde(default)]
    pub prism_inventory: Vec<PrismConfig>,
    #[serde(default)]
    pub inverse_inventory: Vec<InverseImageConfig>,
    #[serde(default)]
    pub placed_prism: Option<PlacedPrism>,
    #[serde(default)]
    pub placed_inverse: Option<PlacedInverseImage>,
    #[serde(default)]
    pub next_item_seq: u32,
}

impl Default for TalentBoard {
    fn default() -> Self {
        Self {
            slots: [
                TalentSlotState::default(),
                TalentSlotState::default(),
                TalentSlotState::default(),
                TalentSlotState::default(),
            ],
            prism_inventory: Vec::new(),
            inverse_inventory: Vec::new(),
            placed_prism: None,
            placed_inverse: None,
            next_item_seq: 1,
        }
    }
}

impl TalentBoard {
    pub fn total_points_spent(&self) -> u32 {
        self.slots.iter().map(|s| s.points_spent()).sum()
    }

    pub fn slot_label(slot_idx: usize) -> &'static str {
        match slot_idx {
            0 => "主神天賦 (GOD)",
            1 => "進階天賦 I",
            2 => "進階天賦 II",
            _ => "進階天賦 III",
        }
    }

    pub fn alloc_id(&mut self, prefix: &str) -> String {
        let id = format!("{}-{}", prefix, self.next_item_seq);
        self.next_item_seq = self.next_item_seq.saturating_add(1);
        id
    }

    pub fn find_prism(&self, id: &str) -> Option<&PrismConfig> {
        self.prism_inventory.iter().find(|p| p.id == id)
    }

    pub fn find_inverse(&self, id: &str) -> Option<&InverseImageConfig> {
        self.inverse_inventory.iter().find(|i| i.id == id)
    }

    pub fn placed_prism_in_slot(&self, slot_idx: usize) -> Option<(&PlacedPrism, &PrismConfig)> {
        let placed = self.placed_prism.as_ref()?;
        if placed.slot_idx != slot_idx {
            return None;
        }
        let cfg = self.find_prism(&placed.prism_id)?;
        Some((placed, cfg))
    }

    pub fn placed_inverse_in_slot(
        &self,
        slot_idx: usize,
    ) -> Option<(&PlacedInverseImage, &InverseImageConfig)> {
        let placed = self.placed_inverse.as_ref()?;
        if placed.slot_idx != slot_idx {
            return None;
        }
        let cfg = self.find_inverse(&placed.inverse_id)?;
        Some((placed, cfg))
    }

    /// 計算所有已放置異度稜鏡範圍內，已投入點數的「傳奇中型天賦」最大數量
    pub fn max_prism_legendary_active_count(&self) -> usize {
        let mut max_cnt = 0usize;
        for slot_idx in 0..self.slots.len() {
            let Some((placed, cfg)) = self.placed_prism_in_slot(slot_idx) else {
                continue;
            };
            let area: BTreeSet<(u8, u8)> = prism_area_cells(placed.x, placed.y, &cfg.area_affix_id)
                .into_iter()
                .collect();
            let nodes = self.resolved_nodes_for_slot(slot_idx);
            let slot_pts = &self.slots[slot_idx].allocated;
            let cnt = nodes
                .iter()
                .filter(|n| {
                    n.def.kind == TalentNodeKind::Legendary
                        && area.contains(&(n.x, n.y))
                        && slot_pts.get(&coord_key(n.x, n.y)).copied().unwrap_or(0) > 0
                })
                .count();
            max_cnt = max_cnt.max(cnt);
        }
        max_cnt
    }

    /// 計算指定槽位經由「異度稜鏡」與「逆像」調整後的實際節點列表
    pub fn resolved_nodes_for_slot(&self, slot_idx: usize) -> Vec<ResolvedTalentNode> {
        let Some(tree) = self.slots.get(slot_idx).and_then(|s| s.tree_def()) else {
            return Vec::new();
        };

        // 檢查逆像
        let inverse_ctx = self.placed_inverse_in_slot(slot_idx).map(|(p, cfg)| {
            let src: BTreeSet<(u8, u8)> = area_3x3(p.x, p.y).into_iter().collect();
            let dst: BTreeSet<(u8, u8)> = area_3x3(reflect_pos(p.x, p.y).0, reflect_pos(p.x, p.y).1)
                .into_iter()
                .collect();
            ((p.x, p.y), cfg, src, dst)
        });

        // 檢查異度稜鏡
        let prism_ctx = self.placed_prism_in_slot(slot_idx).map(|(p, cfg)| {
            let cells: BTreeSet<(u8, u8)> = prism_area_cells(p.x, p.y, &cfg.area_affix_id)
                .into_iter()
                .collect();
            let (rare_target, rare_bonus) = parse_prism_bonus_affix(&cfg.rare_gauge_affix_id);
            let (leg_extra_target, leg_extra_pts) = if cfg.rarity == PrismRarity::Legendary
                && cfg.keep_original_core_penalty.is_none()
            {
                cfg.legendary_gauge_affix_id
                    .as_deref()
                    .map(parse_prism_extra_points_affix)
                    .unwrap_or((None, 0))
            } else {
                (None, 0)
            };
            ((p.x, p.y), cells, rare_target, rare_bonus, leg_extra_target, leg_extra_pts)
        });

        let mut out = Vec::with_capacity(tree.nodes.len() + 9);

        for node in tree.nodes {
            // 若在逆像目標區，原節點被覆蓋移除
            if let Some((_, _, _, ref dst)) = inverse_ctx {
                if dst.contains(&(node.x, node.y)) {
                    continue;
                }
            }

            // 前置節點若被逆像目標區或安裝位覆蓋，則免除前置
            let prereq = node.prereq.and_then(|pr| {
                if let Some((inv_pos, _, _, ref dst)) = inverse_ctx {
                    if dst.contains(&pr) || pr == inv_pos {
                        return None;
                    }
                }
                if let Some((prism_pos, _, _, _, _, _)) = prism_ctx {
                    if pr == prism_pos {
                        return None;
                    }
                }
                Some(pr)
            });

            let mut effective_max_points = node.max_points;
            let mut prism_bonus_affix = None;

            if let Some((prism_pos, ref cells, rare_target, ref rare_bonus, leg_target, leg_pts)) =
                prism_ctx
            {
                let in_area = cells.contains(&(node.x, node.y)) && (node.x, node.y) != prism_pos;
                if in_area {
                    if rare_target == Some(node.kind) {
                        prism_bonus_affix = rare_bonus.clone();
                    }
                    if leg_target == Some(node.kind) && leg_pts > 0 {
                        effective_max_points = effective_max_points.saturating_add(leg_pts);
                    }
                }
            }

            out.push(ResolvedTalentNode {
                def: node,
                x: node.x,
                y: node.y,
                prereq,
                is_reflected: false,
                reflected_effect_pct: None,
                effective_max_points,
                prism_bonus_affix,
            });
        }

        // 附加逆像鏡像區節點（無前置需求）
        if let Some((_, inv_cfg, ref src, _)) = inverse_ctx {
            for node in tree.nodes {
                if src.contains(&(node.x, node.y)) {
                    let (rx, ry) = reflect_pos(node.x, node.y);
                    out.push(ResolvedTalentNode {
                        def: node,
                        x: rx,
                        y: ry,
                        prereq: None,
                        is_reflected: true,
                        reflected_effect_pct: Some(inv_cfg.effect_pct_for(node.kind)),
                        effective_max_points: node.max_points,
                        prism_bonus_affix: None,
                    });
                }
            }
        }

        out
    }

    pub fn node_points(&self, slot_idx: usize, x: u8, y: u8, is_reflected: bool) -> u8 {
        let Some(slot) = self.slots.get(slot_idx) else {
            return 0;
        };
        let key = coord_key(x, y);
        if is_reflected {
            slot.allocated_reflected.get(&key).copied().unwrap_or(0)
        } else {
            slot.allocated.get(&key).copied().unwrap_or(0)
        }
    }

    pub fn is_node_occupied_by_prism_or_inverse(&self, slot_idx: usize, x: u8, y: u8) -> bool {
        if let Some(ref p) = self.placed_prism {
            if p.slot_idx == slot_idx && p.x == x && p.y == y {
                return true;
            }
        }
        if let Some(ref inv) = self.placed_inverse {
            if inv.slot_idx == slot_idx && inv.x == x && inv.y == y {
                return true;
            }
        }
        false
    }

    pub fn can_allocate_node(
        &self,
        slot_idx: usize,
        node: &ResolvedTalentNode,
    ) -> Result<(), &'static str> {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        self.can_allocate_node_in(slot_idx, &nodes, node)
    }

    pub fn can_allocate_node_in(
        &self,
        slot_idx: usize,
        nodes: &[ResolvedTalentNode],
        node: &ResolvedTalentNode,
    ) -> Result<(), &'static str> {
        if self.total_points_spent() >= MAX_TOTAL_TALENT_POINTS {
            return Err("已達總天賦點數上限（115 點）");
        }
        if !node.is_reflected && self.is_node_occupied_by_prism_or_inverse(slot_idx, node.x, node.y)
        {
            return Err("此節點已安裝稜鏡或逆像，無法加點");
        }
        let cur = self.node_points(slot_idx, node.x, node.y, node.is_reflected);
        if cur >= node.effective_max_points {
            return Err("此節點已達加點上限");
        }
        if node.is_reflected {
            // 鏡像區節點無前置需求
            return Ok(());
        }
        // 欄位門檻：第 x 欄需投入 x * 3 點
        let required_pts = (node.x as u32) * 3;
        let spent = self.slots[slot_idx].points_spent();
        if spent < required_pts {
            return Err("尚未滿足此欄位前置天賦點數");
        }
        // 前置連線節點必須先點滿（對標遊戲內規則）
        if let Some((px, py)) = node.prereq {
            let prereq_max = nodes
                .iter()
                .find(|n| !n.is_reflected && n.x == px && n.y == py)
                .map(|n| n.effective_max_points)
                .unwrap_or(1);
            if self.node_points(slot_idx, px, py, false) < prereq_max {
                return Err("需先點滿前置連線天賦");
            }
        }
        Ok(())
    }

    /// 計算點擊目標節點時的加點計畫：若前置連線節點尚未點滿，會依序自動補滿前置鏈後再替目標 +1 點
    pub fn plan_allocate_with_prereqs(
        &self,
        slot_idx: usize,
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        self.plan_allocate_with_prereqs_in(slot_idx, &nodes, x, y, is_reflected)
    }

    pub fn plan_allocate_with_prereqs_in(
        &self,
        slot_idx: usize,
        nodes: &[ResolvedTalentNode],
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let Some(target) = nodes
            .iter()
            .find(|n| n.x == x && n.y == y && n.is_reflected == is_reflected)
        else {
            return Err("找不到目標天賦節點");
        };

        if target.is_reflected {
            if self.total_points_spent() >= MAX_TOTAL_TALENT_POINTS {
                return Err("已達總天賦點數上限（115 點）");
            }
            let cur = self.node_points(slot_idx, x, y, true);
            if cur >= target.effective_max_points {
                return Err("此節點已達加點上限");
            }
            return Ok(vec![PlannedAllocStep {
                x,
                y,
                is_reflected: true,
                from_points: cur,
                to_points: cur + 1,
            }]);
        }

        if self.is_node_occupied_by_prism_or_inverse(slot_idx, target.x, target.y) {
            return Err("此節點已安裝稜鏡或逆像，無法加點");
        }
        let cur_target = self.node_points(slot_idx, target.x, target.y, false);
        if cur_target >= target.effective_max_points {
            return Err("此節點已達加點上限");
        }

        // 沿著 prereq 往回收集前置連線鏈，並反轉為由前往後依序補滿
        let mut ancestors: Vec<&ResolvedTalentNode> = Vec::new();
        let mut cur_prereq = target.prereq;
        let mut visited: BTreeSet<(u8, u8)> = BTreeSet::new();
        visited.insert((target.x, target.y));
        while let Some((px, py)) = cur_prereq {
            if !visited.insert((px, py)) {
                break;
            }
            if let Some(pnode) = nodes.iter().find(|n| !n.is_reflected && n.x == px && n.y == py) {
                ancestors.push(pnode);
                cur_prereq = pnode.prereq;
            } else {
                break;
            }
        }
        ancestors.reverse();

        let mut sim_slot_spent = self
            .slots
            .get(slot_idx)
            .map(|s| s.points_spent())
            .unwrap_or(0);
        let mut sim_total_spent = self.total_points_spent();
        let mut plan: Vec<PlannedAllocStep> = Vec::new();

        for anc in ancestors {
            if self.is_node_occupied_by_prism_or_inverse(slot_idx, anc.x, anc.y) {
                return Err("前置節點已安裝稜鏡或逆像，無法加點");
            }
            let anc_cur = self.node_points(slot_idx, anc.x, anc.y, false);
            let anc_max = anc.effective_max_points;
            if anc_cur < anc_max {
                let req_pts = (anc.x as u32) * 3;
                if sim_slot_spent < req_pts {
                    return Err("尚未滿足前置欄位天賦點數");
                }
                let need = anc_max.saturating_sub(anc_cur);
                if sim_total_spent + (need as u32) > MAX_TOTAL_TALENT_POINTS {
                    return Err("剩餘天賦點數不足以點滿前置連線");
                }
                sim_slot_spent += need as u32;
                sim_total_spent += need as u32;
                plan.push(PlannedAllocStep {
                    x: anc.x,
                    y: anc.y,
                    is_reflected: false,
                    from_points: anc_cur,
                    to_points: anc_max,
                });
            }
        }

        let target_req_pts = (target.x as u32) * 3;
        if sim_slot_spent < target_req_pts {
            return Err("尚未滿足此欄位前置天賦點數");
        }
        if sim_total_spent + 1 > MAX_TOTAL_TALENT_POINTS {
            return Err("已達總天賦點數上限（115 點）");
        }
        plan.push(PlannedAllocStep {
            x: target.x,
            y: target.y,
            is_reflected: false,
            from_points: cur_target,
            to_points: cur_target + 1,
        });
        Ok(plan)
    }

    /// 執行含前置連線自動補滿的加點
    pub fn allocate_node_with_prereqs(
        &mut self,
        slot_idx: usize,
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        let plan = self.plan_allocate_with_prereqs_in(slot_idx, &nodes, x, y, is_reflected)?;
        for step in &plan {
            let key = coord_key(step.x, step.y);
            let map = if step.is_reflected {
                &mut self.slots[slot_idx].allocated_reflected
            } else {
                &mut self.slots[slot_idx].allocated
            };
            map.insert(key, step.to_points);
        }
        Ok(plan)
    }

    pub fn allocate_node(&mut self, slot_idx: usize, x: u8, y: u8, is_reflected: bool) -> bool {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        let Some(node) = nodes
            .iter()
            .find(|n| n.x == x && n.y == y && n.is_reflected == is_reflected)
        else {
            return false;
        };
        if self.can_allocate_node_in(slot_idx, &nodes, node).is_err() {
            return false;
        }
        let key = coord_key(x, y);
        let map = if is_reflected {
            &mut self.slots[slot_idx].allocated_reflected
        } else {
            &mut self.slots[slot_idx].allocated
        };
        let entry = map.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
        true
    }

    pub fn deallocate_node(&mut self, slot_idx: usize, x: u8, y: u8, is_reflected: bool) -> bool {
        let cur = self.node_points(slot_idx, x, y, is_reflected);
        if cur == 0 {
            return false;
        }
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        // 模擬移除 1 點後檢查是否破壞其他真實節點的前置滿點依賴
        if !is_reflected {
            let cur_max = nodes
                .iter()
                .find(|n| !n.is_reflected && n.x == x && n.y == y)
                .map(|n| n.effective_max_points)
                .unwrap_or(1);
            if cur.saturating_sub(1) < cur_max {
                for other in &nodes {
                    if !other.is_reflected && other.prereq == Some((x, y)) {
                        if self.node_points(slot_idx, other.x, other.y, false) > 0 {
                            return false;
                        }
                    }
                }
            }
        }
        // 模擬移除 1 點後檢查是否破壞其他真實節點依賴：
        // 對每個仍有投入點數的真實節點 other (col > 0)，欄位 < other.x 的總點數必須仍 >= other.x * 3
        for other in &nodes {
            if !other.is_reflected && other.x > 0 {
                let pts = self.node_points(slot_idx, other.x, other.y, false);
                let effective_pts = if other.x == x && other.y == y && !is_reflected {
                    pts.saturating_sub(1)
                } else {
                    pts
                };
                if effective_pts > 0 {
                    let mut pts_before_col: u32 = 0;
                    for (k, &v) in &self.slots[slot_idx].allocated {
                        if let Some((kx, ky)) = parse_coord_key(k) {
                            let adj = if !is_reflected && kx == x && ky == y {
                                v.saturating_sub(1)
                            } else {
                                v
                            };
                            if kx < other.x {
                                pts_before_col += adj as u32;
                            }
                        }
                    }
                    // 逆像鏡像點數不計入欄位門檻限制，但總盤面若靠前置欄位解鎖須滿足
                    if pts_before_col < (other.x as u32) * 3 {
                        return false;
                    }
                }
            }
        }

        let key = coord_key(x, y);
        let map = if is_reflected {
            &mut self.slots[slot_idx].allocated_reflected
        } else {
            &mut self.slots[slot_idx].allocated
        };
        if let Some(v) = map.get_mut(&key) {
            if *v <= 1 {
                map.remove(&key);
            } else {
                *v -= 1;
            }
        }
        // 若總點數跌破 12 / 24，清除已不符條件的核心天賦
        let spent_after = self.slots[slot_idx].points_spent();
        if spent_after < 12 {
            self.slots[slot_idx].core_12_id = None;
        }
        if spent_after < 24 {
            self.slots[slot_idx].core_24_id = None;
        }
        true
    }

    /// 計算右鍵退點計畫：若退點會使前置節點低於滿點，將自動連動退回所有相依的後續連線節點，並檢查剩餘欄位門檻
    pub fn plan_deallocate_with_dependents(
        &self,
        slot_idx: usize,
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        self.plan_deallocate_with_dependents_in(slot_idx, &nodes, x, y, is_reflected)
    }

    pub fn plan_deallocate_with_dependents_in(
        &self,
        slot_idx: usize,
        nodes: &[ResolvedTalentNode],
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let cur = self.node_points(slot_idx, x, y, is_reflected);
        if cur == 0 {
            return Err("此節點尚未投入點數");
        }
        if is_reflected {
            return Ok(vec![PlannedAllocStep {
                x,
                y,
                is_reflected: true,
                from_points: cur,
                to_points: cur - 1,
            }]);
        }

        let cur_max = nodes
            .iter()
            .find(|n| !n.is_reflected && n.x == x && n.y == y)
            .map(|n| n.effective_max_points)
            .unwrap_or(1);

        let mut plan: Vec<PlannedAllocStep> = Vec::new();
        let mut removed_map: BTreeMap<(u8, u8), u8> = BTreeMap::new();
        removed_map.insert((x, y), cur - 1);

        // 若退 1 點後低於滿點，沿著連線向下收集所有已投入點數的相依子孫節點並歸零
        if cur.saturating_sub(1) < cur_max {
            let mut queue: std::collections::VecDeque<(u8, u8)> = std::collections::VecDeque::new();
            let mut visited: BTreeSet<(u8, u8)> = BTreeSet::new();
            queue.push_back((x, y));
            visited.insert((x, y));

            let mut dependents: Vec<(u8, u8, u8)> = Vec::new();
            while let Some(parent_pos) = queue.pop_front() {
                for other in nodes {
                    if !other.is_reflected && other.prereq == Some(parent_pos) {
                        let pos = (other.x, other.y);
                        if visited.insert(pos) {
                            let pts = self.node_points(slot_idx, other.x, other.y, false);
                            if pts > 0 {
                                dependents.push((other.x, other.y, pts));
                                removed_map.insert(pos, 0);
                                queue.push_back(pos);
                            }
                        }
                    }
                }
            }
            // 由最末端往回排入計畫
            for (dx, dy, dpts) in dependents.into_iter().rev() {
                plan.push(PlannedAllocStep {
                    x: dx,
                    y: dy,
                    is_reflected: false,
                    from_points: dpts,
                    to_points: 0,
                });
            }
        }

        plan.push(PlannedAllocStep {
            x,
            y,
            is_reflected: false,
            from_points: cur,
            to_points: cur - 1,
        });

        // 驗證退點後所有剩餘仍有點數的真實節點是否仍滿足欄位門檻（col * 3）
        for other in nodes {
            if !other.is_reflected && other.x > 0 {
                let sim_pts = removed_map
                    .get(&(other.x, other.y))
                    .copied()
                    .unwrap_or_else(|| self.node_points(slot_idx, other.x, other.y, false));
                if sim_pts > 0 {
                    let mut pts_before_col: u32 = 0;
                    for (k, &v) in &self.slots[slot_idx].allocated {
                        if let Some((kx, ky)) = parse_coord_key(k) {
                            let adj = removed_map.get(&(kx, ky)).copied().unwrap_or(v);
                            if kx < other.x {
                                pts_before_col += adj as u32;
                            }
                        }
                    }
                    if pts_before_col < (other.x as u32) * 3 {
                        return Err("退點後將低於後續欄位前置點數門檻");
                    }
                }
            }
        }

        Ok(plan)
    }

    /// 執行含相依連線自動連動退回的退點
    pub fn deallocate_node_with_dependents(
        &mut self,
        slot_idx: usize,
        x: u8,
        y: u8,
        is_reflected: bool,
    ) -> Result<Vec<PlannedAllocStep>, &'static str> {
        let nodes = self.resolved_nodes_for_slot(slot_idx);
        let plan = self.plan_deallocate_with_dependents_in(slot_idx, &nodes, x, y, is_reflected)?;
        for step in &plan {
            let key = coord_key(step.x, step.y);
            let map = if step.is_reflected {
                &mut self.slots[slot_idx].allocated_reflected
            } else {
                &mut self.slots[slot_idx].allocated
            };
            if step.to_points == 0 {
                map.remove(&key);
            } else {
                map.insert(key, step.to_points);
            }
        }
        // 若總點數跌破 12 / 24，清除已不符條件的核心天賦
        let spent_after = self.slots[slot_idx].points_spent();
        if spent_after < 12 {
            self.slots[slot_idx].core_12_id = None;
        }
        if spent_after < 24 {
            self.slots[slot_idx].core_24_id = None;
        }
        Ok(plan)
    }

    pub fn select_tree(&mut self, slot_idx: usize, slug: &str) {
        if slot_idx >= 4 {
            return;
        }
        // 切換天賦盤時卸載該槽位上的稜鏡或逆像
        if self.placed_prism.as_ref().is_some_and(|p| p.slot_idx == slot_idx) {
            self.placed_prism = None;
        }
        if self.placed_inverse.as_ref().is_some_and(|p| p.slot_idx == slot_idx) {
            self.placed_inverse = None;
        }
        self.slots[slot_idx].reset_tree();
        self.slots[slot_idx].tree_slug = Some(slug.to_string());
    }

    pub fn can_place_prism(&self, slot_idx: usize, x: u8, y: u8) -> Result<(), &'static str> {
        if slot_idx == 0 {
            return Err("首個主神天賦板無法安裝稜鏡");
        }
        if self
            .placed_inverse
            .as_ref()
            .is_some_and(|inv| inv.slot_idx == slot_idx)
        {
            return Err("同一天賦板無法同時安裝稜鏡與逆像");
        }
        let Some(tree) = self.slots[slot_idx].tree_def() else {
            return Err("請先選擇天賦板");
        };
        if !tree.nodes.iter().any(|n| n.x == x && n.y == y) {
            return Err("必須安裝於真實天賦節點位置");
        }
        if self.node_points(slot_idx, x, y, false) > 0 {
            return Err("僅未加點的節點可安裝稜鏡");
        }
        Ok(())
    }

    pub fn place_prism(&mut self, slot_idx: usize, prism_id: String, x: u8, y: u8) -> Result<(), &'static str> {
        self.can_place_prism(slot_idx, x, y)?;
        self.placed_prism = Some(PlacedPrism {
            slot_idx,
            prism_id,
            x,
            y,
        });
        Ok(())
    }

    pub fn remove_prism(&mut self) {
        self.placed_prism = None;
    }

    pub fn can_place_inverse(&self, slot_idx: usize, x: u8, y: u8) -> Result<(), &'static str> {
        if slot_idx == 0 {
            return Err("首個主神天賦板無法安裝逆像");
        }
        if self
            .placed_prism
            .as_ref()
            .is_some_and(|p| p.slot_idx == slot_idx)
        {
            return Err("同一天賦板無法同時安裝稜鏡與逆像");
        }
        if !is_outer_ring(x, y) {
            return Err("逆像僅可安裝於外圈節點");
        }
        let Some(tree) = self.slots[slot_idx].tree_def() else {
            return Err("請先選擇天賦板");
        };
        if !tree.nodes.iter().any(|n| n.x == x && n.y == y) {
            return Err("必須安裝於真實天賦節點位置");
        }
        if self.node_points(slot_idx, x, y, false) > 0 {
            return Err("僅未加點的節點可安裝逆像");
        }
        Ok(())
    }

    pub fn place_inverse(
        &mut self,
        slot_idx: usize,
        inverse_id: String,
        x: u8,
        y: u8,
    ) -> Result<(), &'static str> {
        self.can_place_inverse(slot_idx, x, y)?;
        // 移除被鏡像目標區覆蓋的原節點點數
        let (rx, ry) = reflect_pos(x, y);
        let dst: BTreeSet<(u8, u8)> = area_3x3(rx, ry).into_iter().collect();
        self.slots[slot_idx].allocated.retain(|k, _| {
            parse_coord_key(k).is_none_or(|pos| !dst.contains(&pos))
        });
        self.slots[slot_idx].allocated_reflected.clear();
        self.placed_inverse = Some(PlacedInverseImage {
            slot_idx,
            inverse_id,
            x,
            y,
        });
        Ok(())
    }

    pub fn remove_inverse(&mut self) {
        if let Some(inv) = self.placed_inverse.take() {
            if let Some(slot) = self.slots.get_mut(inv.slot_idx) {
                slot.allocated_reflected.clear();
            }
        }
    }
}

/// 解析稀有範圍詞綴「範圍內的所有小型/中型天賦還獲得：XXX」
fn parse_prism_bonus_affix(modifier_id: &str) -> (Option<TalentNodeKind>, Option<String>) {
    let Some(affix) = find_prism_gauge_affix(modifier_id) else {
        return (None, None);
    };
    let text = affix.text;
    let target = if text.contains("小型天賦") {
        Some(TalentNodeKind::Micro)
    } else if text.contains("傳奇中型天賦") {
        Some(TalentNodeKind::Legendary)
    } else if text.contains("中型天賦") {
        Some(TalentNodeKind::Medium)
    } else {
        None
    };
    let bonus = text
        .split('：')
        .nth(1)
        .or_else(|| text.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (target, bonus)
}

/// 解析傳奇範圍詞綴「範圍內的所有小型/中型天賦可額外加點 N 次」
fn parse_prism_extra_points_affix(modifier_id: &str) -> (Option<TalentNodeKind>, u8) {
    let Some(affix) = find_prism_gauge_affix(modifier_id) else {
        return (None, 0);
    };
    let text = affix.text;
    if !text.contains("額外加點") {
        return (None, 0);
    }
    let target = if text.contains("小型天賦") {
        Some(TalentNodeKind::Micro)
    } else if text.contains("中型天賦") {
        Some(TalentNodeKind::Medium)
    } else {
        None
    };
    let pts = if text.contains('2') {
        2
    } else if text.contains('1') {
        1
    } else {
        0
    };
    (target, pts)
}

/// 判斷位於 `chars[num_start..num_end]` 的數字是否屬於條件、門檻或冷卻間隔（不應隨天賦點數或逆像縮放）
fn should_skip_scaling_number(chars: &[char], num_start: usize, num_end: usize) -> bool {
    let mut after_idx = num_end;
    while after_idx < chars.len() && chars[after_idx].is_whitespace() {
        after_idx += 1;
    }
    if let Some(&next_c) = chars.get(after_idx) {
        if matches!(next_c, '秒' | '米' | '層' | '层' | '個' | '个') {
            return true;
        }
    }

    let mut clause_start = num_start;
    while clause_start > 0 {
        let prev = chars[clause_start - 1];
        if matches!(prev, '\n' | '，' | ',' | '；' | ';' | '。') {
            break;
        }
        clause_start -= 1;
    }
    let clause_prefix: String = chars[clause_start..num_start].iter().collect();
    if clause_prefix.contains("每") && !clause_prefix.contains("每秒") {
        return true;
    }
    let skip_prefixes = [
        "間隔", "间隔", "冷卻", "冷却", "持續", "持续", "最近", "最多疊加", "最多叠加",
        "固定為", "固定为", "至少",
    ];
    if skip_prefixes.iter().any(|kw| clause_prefix.contains(kw)) {
        return true;
    }
    if clause_prefix.ends_with("近 ") || clause_prefix.ends_with('近') {
        return true;
    }
    false
}

/// 將詞條文字中的成效數值依倍率 `factor` 縮放（條件門檻、距離、層數上限與冷卻秒數保持原值）
pub fn scale_affix_numbers(text: &str, factor: f64) -> String {
    if (factor - 1.0).abs() < 1e-6 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let is_signed_num = (c == '+' || c == '-')
            && i + 1 < chars.len()
            && chars[i + 1].is_ascii_digit();
        let is_plain_num = c.is_ascii_digit();
        if is_signed_num || is_plain_num {
            let start = i;
            let sign = if c == '+' {
                i += 1;
                Some('+')
            } else if c == '-' {
                i += 1;
                Some('-')
            } else {
                None
            };
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num_slice: String = chars[start..i].iter().collect();
            if should_skip_scaling_number(&chars, start, i) {
                out.push_str(&num_slice);
            } else if let Ok(val) = num_slice.parse::<f64>() {
                let scaled = val * factor;
                if sign == Some('+') && scaled >= 0.0 {
                    out.push('+');
                }
                let rounded = (scaled * 100.0).round() / 100.0;
                if (rounded - rounded.round()).abs() < 1e-9 {
                    out.push_str(&format!("{:.0}", rounded.round()));
                } else if (rounded * 10.0 - (rounded * 10.0).round()).abs() < 1e-9 {
                    out.push_str(&format!("{:.1}", rounded));
                } else {
                    out.push_str(&format!("{:.2}", rounded));
                }
            } else {
                out.push_str(&num_slice);
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct TalentBoardEval {
    /// (來源標籤, 詞條文字) 供 calculator.rs 統一解析彙總
    pub entries: Vec<(String, String)>,
    pub total_points: u32,
}

pub fn evaluate_talent_board(board: &TalentBoard) -> TalentBoardEval {
    let mut eval = TalentBoardEval {
        entries: Vec::new(),
        total_points: board.total_points_spent(),
    };

    for slot_idx in 0..4 {
        let slot = &board.slots[slot_idx];
        let Some(tree) = slot.tree_def() else {
            continue;
        };
        let nodes = board.resolved_nodes_for_slot(slot_idx);

        // 1. 節點詞條（含稜鏡範圍附加詞綴 & 逆像倍率）
        for node in &nodes {
            let pts = board.node_points(slot_idx, node.x, node.y, node.is_reflected);
            if pts == 0 {
                continue;
            }
            let mult = if let Some(pct) = node.reflected_effect_pct {
                ((100.0 + pct as f64) / 100.0).max(0.0)
            } else {
                1.0
            };
            let total_factor = (pts as f64) * mult;
            if total_factor > 1e-6 {
                let scaled = scale_affix_numbers(node.def.affix, total_factor);
                let src = if node.is_reflected {
                    format!("天賦:{}(逆像)", tree.name)
                } else {
                    format!("天賦:{}", tree.name)
                };
                eval.entries.push((src, scaled));
            }
            if let Some(ref bonus) = node.prism_bonus_affix {
                let scaled_bonus = scale_affix_numbers(bonus, pts as f64);
                eval.entries.push((
                    format!("稜鏡範圍:{}", tree.name),
                    scaled_bonus,
                ));
            }
        }

        // 判斷此槽位安裝的異度稜鏡是否會替換核心天賦：
        // 只有「詭幻」與「朦朧」不會替換核心天賦；其餘有替換功能的稜鏡若未於傳奇詞綴中選擇 [不替換]，則會覆蓋並替換該天賦板的核心天賦。
        let prism_replaces_core = board
            .placed_prism_in_slot(slot_idx)
            .and_then(|(_, cfg)| {
                let base = find_prism_base_affix(&cfg.base_affix_id)?;
                let keeps_core = cfg.rarity == PrismRarity::Legendary
                    && cfg.keep_original_core_penalty.is_some();
                Some(base.kind == "replacement_core_talent" && !keeps_core)
            })
            .unwrap_or(false);

        // 2. 核心天賦（12 點 & 24 點）
        if let Some(ref c12) = slot.core_12_id {
            if let Some(core) = find_core_talent(c12) {
                eval.entries.push((
                    format!("核心天賦:{}", core.name),
                    core.effect.to_string(),
                ));
            }
        }
        if !prism_replaces_core {
            if let Some(ref c24) = slot.core_24_id {
                if let Some(core) = find_core_talent(c24) {
                    eval.entries.push((
                        format!("核心天賦:{}", core.name),
                        core.effect.to_string(),
                    ));
                }
            }
        }

        // 3. 已安裝於此槽位的異度稜鏡基礎詞條
        if let Some((_, prism_cfg)) = board.placed_prism_in_slot(slot_idx) {
            if let Some(base) = find_prism_base_affix(&prism_cfg.base_affix_id) {
                if base.kind == "replacement_core_talent" {
                    let core_info = PrismConfig::replacement_core_info(&prism_cfg.base_affix_id);
                    let active_keep_pen = if prism_cfg.rarity == PrismRarity::Legendary {
                        prism_cfg.keep_original_core_penalty
                    } else {
                        None
                    };
                    if let Some(pen_idx) = active_keep_pen {
                        let pen_txt = PrismConfig::keep_original_penalty_text(pen_idx);
                        if let Some((cname, ceff)) = core_info {
                            eval.entries.push((
                                format!("異度稜鏡[不替換]:{}", cname),
                                format!("{}\n{}", ceff, pen_txt),
                            ));
                        } else {
                            eval.entries.push((
                                format!("異度稜鏡[不替換]:{}", prism_cfg.display_name()),
                                format!("{}\n{}", base.text, pen_txt),
                            ));
                        }
                    } else if let Some((cname, ceff)) = core_info {
                        eval.entries.push((
                            format!("異度稜鏡[稜鏡覆蓋]:{}", cname),
                            ceff.to_string(),
                        ));
                    } else {
                        eval.entries.push((
                            format!("異度稜鏡:{}", prism_cfg.display_name()),
                            base.text.to_string(),
                        ));
                    }
                } else {
                    eval.entries.push((
                        format!("異度稜鏡:{}", prism_cfg.display_name()),
                        base.text.to_string(),
                    ));
                }
            }
        }
    }

    eval
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_talent_allocation_and_prerequisites() {
        let mut board = TalentBoard::default();
        board.select_tree(0, "God_of_Might");
        let nodes = board.resolved_nodes_for_slot(0);
        // Column 0 node (x=0) can be allocated immediately
        let col0 = nodes.iter().find(|n| n.x == 0).expect("col 0 node");
        assert!(board.allocate_node(0, col0.x, col0.y, false));
        assert_eq!(board.total_points_spent(), 1);
        // Column 1 node (x=1) requires 3 points first
        let col1 = nodes.iter().find(|n| n.x == 1).expect("col 1 node");
        assert!(!board.allocate_node(0, col1.x, col1.y, false));
        // Add 2 more points to col0 -> total 3 points -> col1 unlocks
        assert!(board.allocate_node(0, col0.x, col0.y, false));
        assert!(board.allocate_node(0, col0.x, col0.y, false));
        assert_eq!(board.slots[0].points_spent(), 3);
        // Find a col1 node whose prereq is None or satisfied
        let col1_ready = nodes
            .iter()
            .find(|n| n.x == 1 && (n.prereq.is_none() || n.prereq == Some((col0.x, col0.y))))
            .expect("unlocked col1");
        assert!(board.allocate_node(0, col1_ready.x, col1_ready.y, false));
        assert_eq!(board.total_points_spent(), 4);
        // Cannot deallocate col0 below 3 while col1 has points
        assert!(!board.deallocate_node(0, col0.x, col0.y, false));
        // Deallocate col1 first, then col0 works
        assert!(board.deallocate_node(0, col1_ready.x, col1_ready.y, false));
        assert!(board.deallocate_node(0, col0.x, col0.y, false));
        assert_eq!(board.total_points_spent(), 2);
    }

    #[test]
    fn test_prism_placement_and_bonus_evaluation() {
        let mut board = TalentBoard::default();
        board.select_tree(0, "God_of_Might");
        board.select_tree(1, "The_Brave");

        let prism = PrismConfig::default_new(board.alloc_id("prism"));
        let prism_id = prism.id.clone();
        board.prism_inventory.push(prism);

        // Slot 0 (God tree) cannot place prism
        let n0 = board.slots[0].tree_def().unwrap().nodes[0];
        assert!(board.place_prism(0, prism_id.clone(), n0.x, n0.y).is_err());

        // Slot 1 (Class tree) can place prism on unallocated node
        let n1 = board.slots[1].tree_def().unwrap().nodes[0];
        assert!(board.place_prism(1, prism_id, n1.x, n1.y).is_ok());
        // Cannot allocate on the prism node itself
        assert!(!board.allocate_node(1, n1.x, n1.y, false));

        let eval = evaluate_talent_board(&board);
        assert!(!eval.entries.is_empty(), "prism base affix should evaluate");
    }

    #[test]
    fn test_inverse_image_reflection_no_prereq() {
        let mut board = TalentBoard::default();
        board.select_tree(1, "The_Brave");
        let mut inv = InverseImageConfig::default_new(board.alloc_id("inv"));
        inv.micro_effect_pct = 50; // +50% => 1.5x
        let inv_id = inv.id.clone();
        board.inverse_inventory.push(inv);

        // Find an outer-ring node in The_Brave
        let outer = board.slots[1]
            .tree_def()
            .unwrap()
            .nodes
            .iter()
            .find(|n| is_outer_ring(n.x, n.y))
            .expect("outer node");
        assert!(board.place_inverse(1, inv_id, outer.x, outer.y).is_ok());

        let nodes = board.resolved_nodes_for_slot(1);
        let reflected = nodes.iter().find(|n| n.is_reflected).expect("reflected node");
        // Even with 0 points spent in tree, reflected node can be allocated with no prereq!
        assert!(board.allocate_node(1, reflected.x, reflected.y, true));
        assert_eq!(board.total_points_spent(), 1);
    }

    #[test]
    fn test_scale_affix_numbers() {
        assert_eq!(scale_affix_numbers("+9% 傷害", 3.0), "+27% 傷害");
        assert_eq!(scale_affix_numbers("+6% 攻擊速度\n-4 攻擊技能消耗", 2.0), "+12% 攻擊速度\n-8 攻擊技能消耗");
        assert_eq!(scale_affix_numbers("+9% 傷害", 1.5), "+13.5% 傷害");
        // 條件門檻（每 X 點）與冷卻秒數（間隔 X 秒）不應隨天賦點數或逆像倍率縮放
        assert_eq!(
            scale_affix_numbers("每 6 點智慧， +1 點魔力", 1.4),
            "每 6 點智慧， +1.4 點魔力"
        );
        assert_eq!(
            scale_affix_numbers("施放核心技能時，消耗 4% 當前魔力，間隔 0.03 秒\n額外 +8% 法術傷害", 1.4),
            "施放核心技能時，消耗 5.6% 當前魔力，間隔 0.03 秒\n額外 +11.2% 法術傷害"
        );
        assert_eq!(
            scale_affix_numbers("+30 最大魔力\n擊中時，恢復 6 魔力，間隔0.1秒", 3.0),
            "+90 最大魔力\n擊中時，恢復 18 魔力，間隔0.1秒"
        );
    }

    #[test]
    fn test_prereq_must_be_maxed_and_autofill_chain() {
        let mut board = TalentBoard::default();
        board.select_tree(0, "God_of_Might");
        let nodes = board.resolved_nodes_for_slot(0);
        // 找一組「前置節點上限 >= 2 且有連線後續節點」的配對（優先選欄位較低方便測試）
        let child = nodes
            .iter()
            .filter(|n| !n.is_reflected)
            .find(|n| {
                n.prereq.is_some_and(|(px, py)| {
                    nodes
                        .iter()
                        .any(|p| !p.is_reflected && p.x == px && p.y == py && p.effective_max_points >= 2)
                })
            })
            .expect("linked node with multi-point prereq");
        let (px, py) = child.prereq.unwrap();
        let parent = nodes
            .iter()
            .find(|p| !p.is_reflected && p.x == px && p.y == py)
            .unwrap();

        // 若前置節點所在欄位 > 0，先用其他低欄節點把欄位門檻湊滿
        let mut safety = 0;
        while board.slots[0].points_spent() < (parent.x as u32) * 3 && safety < 50 {
            safety += 1;
            let cur_nodes = board.resolved_nodes_for_slot(0);
            if let Some(filler) = cur_nodes.iter().find(|n| {
                !n.is_reflected
                    && (n.x, n.y) != (parent.x, parent.y)
                    && (n.x, n.y) != (child.x, child.y)
                    && board.can_allocate_node(0, n).is_ok()
            }) {
                assert!(board.allocate_node(0, filler.x, filler.y, false));
            } else {
                break;
            }
        }

        // 1. 只給前置節點點 1 點（未滿）時，直接單點後續節點必須失敗
        assert!(board.allocate_node(0, parent.x, parent.y, false));
        assert!(board.node_points(0, parent.x, parent.y, false) < parent.effective_max_points);
        assert!(board.can_allocate_node(0, child).is_err());
        assert!(!board.allocate_node(0, child.x, child.y, false));

        // 2. 透過 plan_allocate_with_prereqs 預覽：會把前置從 1 補到滿點，再替後續 +1
        let plan = board
            .plan_allocate_with_prereqs(0, child.x, child.y, false)
            .expect("autofill plan should succeed");
        assert!(plan.len() >= 2);
        let p_step = plan.iter().find(|s| (s.x, s.y) == (parent.x, parent.y)).unwrap();
        assert_eq!(p_step.from_points, 1);
        assert_eq!(p_step.to_points, parent.effective_max_points);
        let c_step = plan.last().unwrap();
        assert_eq!((c_step.x, c_step.y), (child.x, child.y));
        assert_eq!(c_step.to_points, 1);

        // 3. 執行自動補滿加點
        let applied = board
            .allocate_node_with_prereqs(0, child.x, child.y, false)
            .expect("autofill allocate should succeed");
        assert_eq!(applied, plan);
        assert_eq!(board.node_points(0, parent.x, parent.y, false), parent.effective_max_points);
        assert_eq!(board.node_points(0, child.x, child.y, false), 1);

        // 4. 後續節點有點數時，不可對前置節點退點（否則前置會低於滿點）
        assert!(!board.deallocate_node(0, parent.x, parent.y, false));

        // 5. 透過連動退點直接對前置節點退點：自動退回後續節點至 0 並替前置節點 -1
        let dealloc_plan = board
            .plan_deallocate_with_dependents(0, parent.x, parent.y, false)
            .expect("cascade deallocate plan should succeed");
        assert!(dealloc_plan.len() >= 2);
        assert!(dealloc_plan
            .iter()
            .any(|s| (s.x, s.y) == (child.x, child.y) && s.to_points == 0));
        assert!(dealloc_plan.iter().any(|s| {
            (s.x, s.y) == (parent.x, parent.y) && s.to_points == parent.effective_max_points - 1
        }));
        let dealloc_applied = board
            .deallocate_node_with_dependents(0, parent.x, parent.y, false)
            .expect("cascade deallocate should succeed");
        assert_eq!(dealloc_applied, dealloc_plan);
        assert_eq!(board.node_points(0, child.x, child.y, false), 0);
        assert_eq!(
            board.node_points(0, parent.x, parent.y, false),
            parent.effective_max_points - 1
        );
    }
}
