use crate::models::ParsedAffix;
use crate::ocr::parse_affix_block;
use crate::tlidb_pacts::{
    DestinyDef, DestinyType, PactspiritDef, RingNodeDef, DESTINY_DEFS, PACTSPIRIT_DEFS,
    RING_NODE_DEFS, UNDETERMINED_FATE_DEFAULT_AFFIX,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const BASE_MICRO_DESTINY_LIMIT: usize = 9;
pub const BASE_MEDIUM_DESTINY_LIMIT: usize = 4;
pub const MAX_UNDETERMINED_CHILD_SLOTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UndeterminedChildKind {
    Micro,
    Medium,
}

impl UndeterminedChildKind {
    pub fn is_medium(self) -> bool {
        matches!(self, UndeterminedChildKind::Medium)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            UndeterminedChildKind::Micro => "小型槽位",
            UndeterminedChildKind::Medium => "中型槽位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndeterminedChildSlot {
    pub kind: UndeterminedChildKind,
    #[serde(default)]
    pub destiny_id: Option<String>,
}

/// 單一契靈扇區（遊戲內三扇區之一：0=左上、1=右上、2=正下）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactSector {
    #[serde(default)]
    pub pact_slug: Option<String>,
    #[serde(default = "default_pact_level")]
    pub level: u8,
    /// 9 個契靈環節點的命運覆蓋（None = 維持該契靈本身的默認天賦）
    /// 順序對應 91TOB ring_slot_order：
    /// Branch 0: [0(小), 1(小), 2(中)]
    /// Branch 1: [3(小), 4(小), 5(中)]
    /// Branch 2: [6(小), 7(小), 8(中)]
    #[serde(default = "default_ring_overrides")]
    pub ring_overrides: [Option<String>; 9],
    /// 是否安裝「未定宿命」展開額外命運子槽位（false 時為默認 +6% 傷害 / +6% 召喚物傷害）
    #[serde(default)]
    pub undetermined_enabled: bool,
    /// 未定宿命展開的子槽位（每扇區至多 5 個，每個可為小型或中型）
    #[serde(default)]
    pub undetermined_children: Vec<UndeterminedChildSlot>,
}

fn default_pact_level() -> u8 {
    6
}

fn default_ring_overrides() -> [Option<String>; 9] {
    std::array::from_fn(|_| None)
}

impl Default for PactSector {
    fn default() -> Self {
        Self {
            pact_slug: None,
            level: 6,
            ring_overrides: default_ring_overrides(),
            undetermined_enabled: false,
            undetermined_children: Vec::new(),
        }
    }
}

impl PactSector {
    pub fn pact_def(&self) -> Option<&'static PactspiritDef> {
        let slug = self.pact_slug.as_deref()?;
        find_pactspirit(slug)
    }

    /// 切換契靈（保留已覆蓋的命運與未定宿命配置，與遊戲內換契靈邏輯一致）
    pub fn set_pact(&mut self, slug: Option<String>) {
        self.pact_slug = slug;
        self.level = self.level.clamp(1, 6);
    }

    /// 重置本扇區所有命運覆蓋為默認契靈天賦，並收合未定宿命
    pub fn reset_destinies(&mut self) {
        self.ring_overrides = default_ring_overrides();
        self.undetermined_enabled = false;
        self.undetermined_children.clear();
    }

    /// 預設套用未定宿命配置（例如 2小+1中、3小、5小 等）
    pub fn apply_undetermined_layout(&mut self, kinds: &[UndeterminedChildKind]) {
        self.undetermined_enabled = !kinds.is_empty();
        let mut next = Vec::with_capacity(kinds.len().min(MAX_UNDETERMINED_CHILD_SLOTS));
        for (i, &k) in kinds.iter().take(MAX_UNDETERMINED_CHILD_SLOTS).enumerate() {
            let keep_id = self
                .undetermined_children
                .get(i)
                .filter(|old| old.kind == k)
                .and_then(|old| old.destiny_id.clone());
            next.push(UndeterminedChildSlot {
                kind: k,
                destiny_id: keep_id,
            });
        }
        self.undetermined_children = next;
    }

    pub fn add_undetermined_child(&mut self, kind: UndeterminedChildKind) -> bool {
        if self.undetermined_children.len() >= MAX_UNDETERMINED_CHILD_SLOTS {
            return false;
        }
        self.undetermined_enabled = true;
        self.undetermined_children.push(UndeterminedChildSlot {
            kind,
            destiny_id: None,
        });
        true
    }

    pub fn remove_undetermined_child(&mut self, idx: usize) {
        if idx < self.undetermined_children.len() {
            self.undetermined_children.remove(idx);
            if self.undetermined_children.is_empty() {
                self.undetermined_enabled = false;
            }
        }
    }

    pub fn set_undetermined_child_kind(&mut self, idx: usize, kind: UndeterminedChildKind) {
        if let Some(slot) = self.undetermined_children.get_mut(idx) {
            if slot.kind != kind {
                slot.kind = kind;
                slot.destiny_id = None; // 型別改變時清空不匹配的命運
            }
        }
    }
}

/// 完整的三扇區契約天命盤（對應遊戲內「契約」介面）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactBoard {
    #[serde(default)]
    pub sectors: [PactSector; 3],
}

impl Default for PactBoard {
    fn default() -> Self {
        Self {
            sectors: [
                PactSector::default(),
                PactSector::default(),
                PactSector::default(),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PactNodeRef {
    /// 契靈本體頭像 / 核心大節點
    Core(usize),
    /// 9 個環節點之一 (sector 0..3, ring_idx 0..9)
    Ring(usize, usize),
    /// 未定宿命主節點 (sector 0..3)
    UndeterminedRoot(usize),
    /// 未定宿命展開的子槽位 (sector 0..3, child_idx 0..5)
    UndeterminedChild(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualKismetStatus {
    NotDual,
    ActivePaired,
    Unpaired,
    OverLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PactEffectInactiveReason {
    /// 正常生效
    None,
    /// 雙生天命成對的第 2 顆（效果已由首顆合併計入，非失效）
    DualPairedSecond,
    /// 雙生天命僅裝 1 顆，尚未配對
    DualUnpaired,
    /// 雙生天命超過 2 顆上限（第 3 顆起）
    DualOverLimit,
    /// 小/中天命數量超過槽位上限或槽位型別不符
    SlotOverLimit,
}

#[derive(Debug, Clone, Default)]
pub struct PactBoardLimits {
    pub used_micro: usize,
    pub max_micro: usize,
    pub used_medium: usize,
    pub max_medium: usize,
    pub expanded_micro: usize,
    pub expanded_medium: usize,
    pub total_expanded_slots: usize,
    pub max_expanded_slots: usize,
}

#[allow(dead_code)]
impl PactBoardLimits {
    pub fn micro_full(&self) -> bool {
        self.used_micro >= self.max_micro
    }
    pub fn medium_full(&self) -> bool {
        self.used_medium >= self.max_medium
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PactActiveEffect {
    pub sector_idx: usize,
    pub source_label: String,
    pub title: String,
    pub raw_text: String,
    pub is_overridden: bool,
    pub dual_status: DualKismetStatus,
    pub inactive_reason: PactEffectInactiveReason,
    pub active: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PactBoardEval {
    pub limits: PactBoardLimits,
    pub effects: Vec<PactActiveEffect>,
    pub dual_status_by_node: HashMap<(usize, usize, bool), DualKismetStatus>,
    pub warnings: Vec<String>,
}

impl PactBoardEval {
    /// 轉換成 DPS 引擎可用的 ParsedAffix 列表（僅納入 active=true 且非條件頁開關的詞條，避免條件詞綴未勾選即常駐生效）
    pub fn to_parsed_affixes(&self) -> Vec<(String, ParsedAffix)> {
        let mut out = Vec::new();
        for eff in &self.effects {
            if !eff.active {
                continue;
            }
            let normalized = normalize_range_affix_to_max(&eff.raw_text);
            let parsed = parse_affix_block(&normalized, 0.96, 0.85);
            for a in parsed {
                if crate::effects::conditions::should_expose_as_condition(&a.raw_text) {
                    continue;
                }
                out.push((eff.source_label.clone(), a));
            }
        }
        out
    }
}

pub fn is_ring_slot_medium(ring_idx: usize) -> bool {
    ring_idx % 3 == 2
}

pub fn find_pactspirit(slug: &str) -> Option<&'static PactspiritDef> {
    PACTSPIRIT_DEFS.iter().find(|p| p.slug == slug)
}

pub fn find_destiny(id: &str) -> Option<&'static DestinyDef> {
    DESTINY_DEFS.iter().find(|d| d.id == id)
}

pub fn ring_node_def_for(pact: &PactspiritDef, ring_idx: usize) -> &'static RingNodeDef {
    let idx = *pact.ring_indices.get(ring_idx).unwrap_or(&0) as usize;
    RING_NODE_DEFS.get(idx).unwrap_or(&RING_NODE_DEFS[0])
}

pub fn destiny_fits_slot(destiny: &DestinyDef, is_medium_slot: bool) -> bool {
    match destiny.destiny_type {
        DestinyType::MicroFate => !is_medium_slot,
        DestinyType::MediumFate | DestinyType::Kismet | DestinyType::DualKismet => is_medium_slot,
        DestinyType::UndeterminedFate => false,
    }
}

/// 計算目前天命盤的小型／中型命運使用量與上限（含未定宿命擴充）
pub fn compute_board_limits(board: &PactBoard) -> PactBoardLimits {
    let mut used_micro = 0usize;
    let mut used_medium = 0usize;
    let mut expanded_micro = 0usize;
    let mut expanded_medium = 0usize;

    for sec in &board.sectors {
        for (i, ov) in sec.ring_overrides.iter().enumerate() {
            if ov.is_some() {
                if is_ring_slot_medium(i) {
                    used_medium += 1;
                } else {
                    used_micro += 1;
                }
            }
        }
        if sec.undetermined_enabled {
            for ch in sec.undetermined_children.iter().take(MAX_UNDETERMINED_CHILD_SLOTS) {
                if ch.kind.is_medium() {
                    expanded_medium += 1;
                    if ch.destiny_id.is_some() {
                        used_medium += 1;
                    }
                } else {
                    expanded_micro += 1;
                    if ch.destiny_id.is_some() {
                        used_micro += 1;
                    }
                }
            }
        }
    }

    PactBoardLimits {
        used_micro,
        max_micro: BASE_MICRO_DESTINY_LIMIT + expanded_micro,
        used_medium,
        max_medium: BASE_MEDIUM_DESTINY_LIMIT + expanded_medium,
        expanded_micro,
        expanded_medium,
        total_expanded_slots: expanded_micro + expanded_medium,
        max_expanded_slots: MAX_UNDETERMINED_CHILD_SLOTS * 3,
    }
}

impl PactBoard {
    /// 嘗試在指定環節點安裝/覆蓋命運（會檢查型別相容與小型 9 / 中型 4 + 未定擴充上限）
    pub fn try_set_ring_destiny(
        &mut self,
        sector_idx: usize,
        ring_idx: usize,
        destiny_id: Option<String>,
    ) -> Result<(), String> {
        if sector_idx >= 3 || ring_idx >= 9 {
            return Err("節點索引超出範圍".into());
        }
        let Some(id) = destiny_id else {
            self.sectors[sector_idx].ring_overrides[ring_idx] = None;
            return Ok(());
        };
        let Some(def) = find_destiny(&id) else {
            return Err(format!("找不到命運 ID: {}", id));
        };
        let is_med = is_ring_slot_medium(ring_idx);
        if !destiny_fits_slot(def, is_med) {
            return Err(if is_med {
                "中型節點僅能安裝中型宿命／天命／雙生天命".into()
            } else {
                "小型節點僅能安裝小型宿命".into()
            });
        }
        let already_occupied = self.sectors[sector_idx].ring_overrides[ring_idx].is_some();
        let limits = compute_board_limits(self);
        if !already_occupied {
            if is_med && limits.used_medium >= limits.max_medium {
                return Err(format!(
                    "已達中型命運上限 ({}/{})，請透過「未定宿命」展開更多中型子槽位",
                    limits.used_medium, limits.max_medium
                ));
            }
            if !is_med && limits.used_micro >= limits.max_micro {
                return Err(format!(
                    "已達小型命運上限 ({}/{})，請透過「未定宿命」展開更多小型子槽位",
                    limits.used_micro, limits.max_micro
                ));
            }
        }
        self.sectors[sector_idx].ring_overrides[ring_idx] = Some(id);
        Ok(())
    }

    /// 嘗試在未定宿命子槽位安裝命運
    pub fn try_set_undetermined_child_destiny(
        &mut self,
        sector_idx: usize,
        child_idx: usize,
        destiny_id: Option<String>,
    ) -> Result<(), String> {
        if sector_idx >= 3 || child_idx >= self.sectors[sector_idx].undetermined_children.len() {
            return Err("未定宿命子槽位索引超出範圍".into());
        }
        let Some(id) = destiny_id else {
            self.sectors[sector_idx].undetermined_children[child_idx].destiny_id = None;
            return Ok(());
        };
        let Some(def) = find_destiny(&id) else {
            return Err(format!("找不到命運 ID: {}", id));
        };
        let is_med = self.sectors[sector_idx].undetermined_children[child_idx]
            .kind
            .is_medium();
        if !destiny_fits_slot(def, is_med) {
            return Err(if is_med {
                "中型子槽位僅能安裝中型宿命／天命／雙生天命".into()
            } else {
                "小型子槽位僅能安裝小型宿命".into()
            });
        }
        let already_occupied = self.sectors[sector_idx].undetermined_children[child_idx]
            .destiny_id
            .is_some();
        let limits = compute_board_limits(self);
        if !already_occupied {
            if is_med && limits.used_medium >= limits.max_medium {
                return Err(format!(
                    "已達中型命運上限 ({}/{})",
                    limits.used_medium, limits.max_medium
                ));
            }
            if !is_med && limits.used_micro >= limits.max_micro {
                return Err(format!(
                    "已達小型命運上限 ({}/{})",
                    limits.used_micro, limits.max_micro
                ));
            }
        }
        self.sectors[sector_idx].undetermined_children[child_idx].destiny_id = Some(id);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        for sec in &mut self.sectors {
            sec.reset_destinies();
        }
    }
}

/// 將區間寫法如 `+(14–18)% 攻擊傷害` 或 `+(5–7.5)%` 正規化為最大值 `+18% 攻擊傷害` 供 DPS 解析器計算
pub fn normalize_range_affix_to_max(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '(' {
            // Find matching ')'
            if let Some(close_rel) = chars[i + 1..].iter().position(|&c| c == ')') {
                let inner: String = chars[i + 1..i + 1 + close_rel].iter().collect();
                // Check if inner looks like "num–num" or "num-num"
                let sep = if inner.contains('–') {
                    Some('–')
                } else if inner.contains('-') {
                    Some('-')
                } else {
                    None
                };
                if let Some(s) = sep {
                    let parts: Vec<&str> = inner.split(s).collect();
                    if parts.len() == 2
                        && parts[0].trim().parse::<f64>().is_ok()
                        && parts[1].trim().parse::<f64>().is_ok()
                    {
                        out.push_str(parts[1].trim());
                        i = i + 2 + close_rel;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 完整評估整個三扇區契約天命盤：
/// - 各契靈 1~6 級核心大節點
/// - 9 個環節點（默認契靈天賦 / 覆蓋命運）
/// - 未定宿命（未展開默認 +6% 傷 / 展開子槽位命運）
/// - 雙生天命全盤配對判定（滿 2 個生效 1 次、單個未配對不生效、第 3 個以上超出上限不生效）
pub fn evaluate_pact_board(board: &PactBoard) -> PactBoardEval {
    let mut eval = PactBoardEval {
        limits: compute_board_limits(board),
        ..Default::default()
    };

    // Pass 0: 強制檢核槽位型別相容性與小型／中型命運安裝上限（防呆 JSON 繞過 UI 超額安裝）
    let mut allowed_destiny_slots: std::collections::HashSet<(usize, usize, bool)> =
        std::collections::HashSet::new();
    let mut applied_micro = 0usize;
    let mut applied_medium = 0usize;
    let mut mismatched_slot_count = 0usize;

    for (s_idx, sec) in board.sectors.iter().enumerate() {
        for (r_idx, ov) in sec.ring_overrides.iter().enumerate() {
            if let Some(id) = ov {
                if let Some(d) = find_destiny(id) {
                    let is_med = is_ring_slot_medium(r_idx);
                    if !destiny_fits_slot(d, is_med) {
                        mismatched_slot_count += 1;
                        continue;
                    }
                    if is_med {
                        if applied_medium < eval.limits.max_medium {
                            applied_medium += 1;
                            allowed_destiny_slots.insert((s_idx, r_idx, false));
                        }
                    } else if applied_micro < eval.limits.max_micro {
                        applied_micro += 1;
                        allowed_destiny_slots.insert((s_idx, r_idx, false));
                    }
                }
            }
        }
        if sec.undetermined_enabled {
            for (c_idx, ch) in sec
                .undetermined_children
                .iter()
                .take(MAX_UNDETERMINED_CHILD_SLOTS)
                .enumerate()
            {
                if let Some(id) = &ch.destiny_id {
                    if let Some(d) = find_destiny(id) {
                        let is_med = ch.kind.is_medium();
                        if !destiny_fits_slot(d, is_med) {
                            mismatched_slot_count += 1;
                            continue;
                        }
                        if is_med {
                            if applied_medium < eval.limits.max_medium {
                                applied_medium += 1;
                                allowed_destiny_slots.insert((s_idx, c_idx, true));
                            }
                        } else if applied_micro < eval.limits.max_micro {
                            applied_micro += 1;
                            allowed_destiny_slots.insert((s_idx, c_idx, true));
                        }
                    }
                }
            }
        }
    }

    if mismatched_slot_count > 0 {
        eval.warnings.push(format!(
            "[契約天命] 偵測到 {} 個命運與槽位型別不符，已停用不計入 DPS",
            mismatched_slot_count
        ));
    }

    // Pass 1: count Dual Kismet occurrences across the entire 3-sector board (only within legal limits!)
    let mut dual_total_counts: HashMap<&'static str, usize> = HashMap::new();
    for (s_idx, sec) in board.sectors.iter().enumerate() {
        for (r_idx, ov) in sec.ring_overrides.iter().enumerate() {
            if !allowed_destiny_slots.contains(&(s_idx, r_idx, false)) {
                continue;
            }
            if let Some(id) = ov {
                if let Some(d) = find_destiny(id) {
                    if d.destiny_type == DestinyType::DualKismet && !d.pair_key.is_empty() {
                        *dual_total_counts.entry(d.pair_key).or_insert(0) += 1;
                    }
                }
            }
        }
        if sec.undetermined_enabled {
            for (c_idx, ch) in sec
                .undetermined_children
                .iter()
                .take(MAX_UNDETERMINED_CHILD_SLOTS)
                .enumerate()
            {
                if !allowed_destiny_slots.contains(&(s_idx, c_idx, true)) {
                    continue;
                }
                if let Some(id) = &ch.destiny_id {
                    if let Some(d) = find_destiny(id) {
                        if d.destiny_type == DestinyType::DualKismet && !d.pair_key.is_empty() {
                            *dual_total_counts.entry(d.pair_key).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
    }

    let mut dual_seen_counts: HashMap<&'static str, usize> = HashMap::new();
    let mut dual_applied_once: HashMap<&'static str, bool> = HashMap::new();

    // Helper closure to evaluate a destiny installation and its Dual Kismet status
    let mut classify_dual = |def: &'static DestinyDef,
                             sector_idx: usize,
                             slot_idx: usize,
                             is_child: bool,
                             allowed: bool|
     -> (DualKismetStatus, bool, PactEffectInactiveReason) {
        if !allowed {
            eval.dual_status_by_node
                .insert((sector_idx, slot_idx, is_child), DualKismetStatus::OverLimit);
            return (
                DualKismetStatus::OverLimit,
                false,
                PactEffectInactiveReason::SlotOverLimit,
            );
        }
        if def.destiny_type != DestinyType::DualKismet || def.pair_key.is_empty() {
            return (
                DualKismetStatus::NotDual,
                true,
                PactEffectInactiveReason::None,
            );
        }
        let total = *dual_total_counts.get(def.pair_key).unwrap_or(&0);
        let seen = dual_seen_counts.entry(def.pair_key).or_insert(0);
        *seen += 1;
        let (status, should_apply, inactive_reason) = if total < 2 {
            (
                DualKismetStatus::Unpaired,
                false,
                PactEffectInactiveReason::DualUnpaired,
            )
        } else if *seen <= 2 {
            // Pair is active, but its effect applies ONCE for the pair (not doubled!)
            let already = *dual_applied_once.get(def.pair_key).unwrap_or(&false);
            if !already {
                dual_applied_once.insert(def.pair_key, true);
                (
                    DualKismetStatus::ActivePaired,
                    true,
                    PactEffectInactiveReason::None,
                )
            } else {
                (
                    DualKismetStatus::ActivePaired,
                    false,
                    PactEffectInactiveReason::DualPairedSecond,
                )
            }
        } else {
            (
                DualKismetStatus::OverLimit,
                false,
                PactEffectInactiveReason::DualOverLimit,
            )
        };
        eval.dual_status_by_node
            .insert((sector_idx, slot_idx, is_child), status);
        (status, should_apply, inactive_reason)
    };

    // Pass 2: collect all active effects
    let sector_names = ["扇區①", "扇區②", "扇區③"];
    let mut seen_pact_slugs: std::collections::HashSet<&'static str> =
        std::collections::HashSet::new();
    for (s_idx, sec) in board.sectors.iter().enumerate() {
        let pact_opt = sec.pact_def();
        let is_dup_pact = pact_opt.is_some_and(|p| !seen_pact_slugs.insert(p.slug));
        if is_dup_pact {
            if let Some(p) = pact_opt {
                eval.warnings.push(format!(
                    "[契約天命 · {}] 重複裝備契靈「{}」，核心與默認天賦未重複計入",
                    sector_names[s_idx], p.name
                ));
            }
        }
        let effective_pact = if is_dup_pact { None } else { pact_opt };
        let pact_label = effective_pact
            .map(|p| format!("{} Lv.{}", p.name, sec.level.clamp(1, 6)))
            .unwrap_or_else(|| format!("{} (未選契靈)", sector_names[s_idx]));

        // 1. Core node (if pact selected and not duplicated)
        if let Some(pact) = effective_pact {
            let lv_idx = (sec.level.clamp(1, 6) - 1) as usize;
            let core_text = pact.core_levels[lv_idx];
            if !core_text.trim().is_empty() {
                eval.effects.push(PactActiveEffect {
                    sector_idx: s_idx,
                    source_label: format!("契靈核心:{}", pact.name),
                    title: format!("{} · {}", pact.name, pact.core_name),
                    raw_text: core_text.to_string(),
                    is_overridden: false,
                    dual_status: DualKismetStatus::NotDual,
                    inactive_reason: PactEffectInactiveReason::None,
                    active: true,
                });
            }
        }

        // 計算本扇區（整條契約分支：包含 9 個環槽位與未定宿命擴充槽位）的「天命：星軌」小型宿命增幅倍率（每顆 +45%）
        let mut sector_micro_mult = 1.0_f64;
        for r_idx in 0..9 {
            if allowed_destiny_slots.contains(&(s_idx, r_idx, false))
                && sec.ring_overrides[r_idx].as_deref() == Some("kismet_star_trail")
            {
                sector_micro_mult += 0.45;
            }
        }
        if sec.undetermined_enabled {
            for (c_idx, ch) in sec
                .undetermined_children
                .iter()
                .take(MAX_UNDETERMINED_CHILD_SLOTS)
                .enumerate()
            {
                if allowed_destiny_slots.contains(&(s_idx, c_idx, true))
                    && ch.destiny_id.as_deref() == Some("kismet_star_trail")
                {
                    sector_micro_mult += 0.45;
                }
            }
        }

        // 2. 9 ring nodes
        for (r_idx, ov) in sec.ring_overrides.iter().enumerate() {
            if let Some(dest_id) = ov {
                if let Some(def) = find_destiny(dest_id) {
                    let allowed = allowed_destiny_slots.contains(&(s_idx, r_idx, false));
                    let (dual_status, apply, inactive_reason) =
                        classify_dual(def, s_idx, r_idx, false, allowed);
                    let mut clean_text = def
                        .affix_text
                        .replace("如果契約板上存在兩個該天命，啟動以下效果：\n", "")
                        .replace("如果契約板上存在兩個該天命，啟動以下效果：", "");
                    let micro_mult = if def.destiny_type == DestinyType::MicroFate {
                        sector_micro_mult
                    } else {
                        1.0
                    };
                    if allowed && micro_mult > 1.0 + 1e-6 {
                        let norm = normalize_range_affix_to_max(&clean_text);
                        clean_text = crate::talents::scale_affix_numbers(&norm, micro_mult);
                    }
                    let title = if !allowed {
                        format!("{} [超限未生效]", def.name)
                    } else if micro_mult > 1.0 + 1e-6 {
                        format!("{} [星軌 +{:.0}%]", def.name, (micro_mult - 1.0) * 100.0)
                    } else {
                        def.name.to_string()
                    };
                    eval.effects.push(PactActiveEffect {
                        sector_idx: s_idx,
                        source_label: if allowed && micro_mult > 1.0 + 1e-6 {
                            format!("命運:{}[星軌+{:.0}%]", def.name, (micro_mult - 1.0) * 100.0)
                        } else {
                            format!("命運:{}", def.name)
                        },
                        title,
                        raw_text: clean_text,
                        is_overridden: true,
                        dual_status,
                        inactive_reason,
                        active: apply,
                    });
                }
            } else if let Some(pact) = effective_pact {
                // Default pactspirit ring talent
                let rdef = ring_node_def_for(pact, r_idx);
                eval.effects.push(PactActiveEffect {
                    sector_idx: s_idx,
                    source_label: format!("契靈天賦:{}", pact.name),
                    title: format!("{} · {}", pact_label, rdef.name),
                    raw_text: rdef.affix_text.to_string(),
                    is_overridden: false,
                    dual_status: DualKismetStatus::NotDual,
                    inactive_reason: PactEffectInactiveReason::None,
                    active: true,
                });
            }
        }

        // 3. Undetermined Fate node
        if !sec.undetermined_enabled {
            // Only grant default undetermined node bonus if a pactspirit is equipped in this sector
            if effective_pact.is_some() {
                eval.effects.push(PactActiveEffect {
                    sector_idx: s_idx,
                    source_label: format!("未定宿命(默認):{}", sector_names[s_idx]),
                    title: format!("{} · 未定宿命（未展開）", sector_names[s_idx]),
                    raw_text: UNDETERMINED_FATE_DEFAULT_AFFIX.to_string(),
                    is_overridden: false,
                    dual_status: DualKismetStatus::NotDual,
                    inactive_reason: PactEffectInactiveReason::None,
                    active: true,
                });
            }
        } else {
            for (c_idx, ch) in sec
                .undetermined_children
                .iter()
                .take(MAX_UNDETERMINED_CHILD_SLOTS)
                .enumerate()
            {
                if let Some(dest_id) = &ch.destiny_id {
                    if let Some(def) = find_destiny(dest_id) {
                        let allowed = allowed_destiny_slots.contains(&(s_idx, c_idx, true));
                        let (dual_status, apply, inactive_reason) =
                            classify_dual(def, s_idx, c_idx, true, allowed);
                        let mut clean_text = def
                            .affix_text
                            .replace("如果契約板上存在兩個該天命，啟動以下效果：\n", "")
                            .replace("如果契約板上存在兩個該天命，啟動以下效果：", "");
                        let micro_mult = if def.destiny_type == DestinyType::MicroFate {
                            sector_micro_mult
                        } else {
                            1.0
                        };
                        if allowed && micro_mult > 1.0 + 1e-6 {
                            let norm = normalize_range_affix_to_max(&clean_text);
                            clean_text = crate::talents::scale_affix_numbers(&norm, micro_mult);
                        }
                        let title = if !allowed {
                            format!("{} [擴充·超限未生效]", def.name)
                        } else if micro_mult > 1.0 + 1e-6 {
                            format!("{} [擴充·星軌 +{:.0}%]", def.name, (micro_mult - 1.0) * 100.0)
                        } else {
                            format!("{} [擴充]", def.name)
                        };
                        eval.effects.push(PactActiveEffect {
                            sector_idx: s_idx,
                            source_label: if allowed && micro_mult > 1.0 + 1e-6 {
                                format!("未定擴充:{}[星軌+{:.0}%]", def.name, (micro_mult - 1.0) * 100.0)
                            } else {
                                format!("未定擴充:{}", def.name)
                            },
                            title,
                            raw_text: clean_text,
                            is_overridden: true,
                            dual_status,
                            inactive_reason,
                            active: apply,
                        });
                    }
                }
            }
        }
    }

    // Collect human-readable warnings
    if eval.limits.used_micro > eval.limits.max_micro {
        eval.warnings.push(format!(
            "小型命運超出上限 ({}/{})",
            eval.limits.used_micro, eval.limits.max_micro
        ));
    }
    if eval.limits.used_medium > eval.limits.max_medium {
        eval.warnings.push(format!(
            "中型命運超出上限 ({}/{})",
            eval.limits.used_medium, eval.limits.max_medium
        ));
    }
    for (pk, cnt) in &dual_total_counts {
        if *cnt == 1 {
            let name = DESTINY_DEFS
                .iter()
                .find(|d| d.pair_key == *pk)
                .map(|d| d.name)
                .unwrap_or(pk);
            eval.warnings
                .push(format!("「{}」僅安裝 1 個，需成對（2 個）才會生效", name));
        } else if *cnt > 2 {
            let name = DESTINY_DEFS
                .iter()
                .find(|d| d.pair_key == *pk)
                .map(|d| d.name)
                .unwrap_or(pk);
            eval.warnings
                .push(format!("「{}」安裝了 {} 個，超過 2 個的部分不會生效", name, cnt));
        }
    }

    eval
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn star_trail_boosts_micro_fates_across_entire_sector_and_undetermined() {
        let micro = DESTINY_DEFS
            .iter()
            .find(|d| d.destiny_type == DestinyType::MicroFate && d.affix_text.contains('%'))
            .expect("should have at least one percentage MicroFate");

        let mut base_board = PactBoard::default();
        // 扇區 0：環上安裝 2 顆小型宿命（不同子段）＋未定宿命安裝 1 顆小型宿命
        base_board
            .try_set_ring_destiny(0, 0, Some(micro.id.to_string()))
            .unwrap();
        base_board
            .try_set_ring_destiny(0, 3, Some(micro.id.to_string()))
            .unwrap();
        // 扇區 1：安裝 1 顆小型宿命（不應受到扇區 0 星軌影響）
        base_board
            .try_set_ring_destiny(1, 0, Some(micro.id.to_string()))
            .unwrap();
        base_board.sectors[0].apply_undetermined_layout(&[
            UndeterminedChildKind::Micro,
            UndeterminedChildKind::Medium,
        ]);
        base_board
            .try_set_undetermined_child_destiny(0, 0, Some(micro.id.to_string()))
            .unwrap();

        let base_text = normalize_range_affix_to_max(micro.affix_text);
        let expected_boosted_2 = crate::talents::scale_affix_numbers(&base_text, 1.90);

        let mut star_board = base_board.clone();
        // 扇區 0 環上裝 1 顆星軌 + 未定宿命裝 1 顆星軌 → 整個扇區 0 共 +90%
        star_board
            .try_set_ring_destiny(0, 2, Some("kismet_star_trail".to_string()))
            .unwrap();
        star_board
            .try_set_undetermined_child_destiny(0, 1, Some("kismet_star_trail".to_string()))
            .unwrap();

        let star_eval = evaluate_pact_board(&star_board);
        let boosted_count = star_eval
            .effects
            .iter()
            .filter(|e| {
                e.active
                    && e.sector_idx == 0
                    && e.title.contains("星軌 +90%")
                    && e.raw_text == expected_boosted_2
            })
            .count();
        assert_eq!(
            boosted_count, 3,
            "同一扇區（環上全部槽位＋未定宿命擴充槽位）的 3 顆小型宿命都應疊加該扇區全部星軌（+90%）"
        );
        // 扇區 1 不受扇區 0 星軌影響
        let unboosted_in_sector1 = star_eval
            .effects
            .iter()
            .any(|e| e.active && e.sector_idx == 1 && e.title == micro.name && e.raw_text == micro.affix_text);
        assert!(
            unboosted_in_sector1,
            "其他扇區的小型宿命不應受到扇區 0 星軌影響"
        );
    }

    #[test]
    fn star_trail_three_stacks_with_undetermined_aura_micro_fates() {
        let mut board = PactBoard::default();
        board.sectors[2].pact_slug = Some("Preserver_of_Eternity".to_string());
        board.sectors[2].level = 6;
        for idx in [0, 1, 3, 4, 6, 7] {
            board
                .try_set_ring_destiny(2, idx, Some("micro_fate_aura_effect".to_string()))
                .unwrap();
        }
        for idx in [2, 5, 8] {
            board
                .try_set_ring_destiny(2, idx, Some("kismet_star_trail".to_string()))
                .unwrap();
        }
        board.sectors[2].apply_undetermined_layout(&[
            UndeterminedChildKind::Micro,
            UndeterminedChildKind::Micro,
            UndeterminedChildKind::Micro,
            UndeterminedChildKind::Micro,
        ]);
        for c_idx in 0..4 {
            board
                .try_set_undetermined_child_destiny(
                    2,
                    c_idx,
                    Some("micro_fate_aura_effect".to_string()),
                )
                .unwrap();
        }

        let eval = evaluate_pact_board(&board);
        let boosted: Vec<_> = eval
            .effects
            .iter()
            .filter(|e| e.active && e.sector_idx == 2 && e.raw_text.contains("光環效果"))
            .collect();
        assert_eq!(boosted.len(), 10, "環上 6 顆＋未定 4 顆共 10 顆光環效果小型宿命");
        for e in boosted {
            assert!(
                e.title.contains("星軌 +135%"),
                "預期標題含「星軌 +135%」，實際：{}",
                e.title
            );
            assert_eq!(e.raw_text, "+7.05% 光環效果");
        }
    }
}
