//! 自動／光環詛咒領域模型（`effects/curses.rs`）
//!
//! 取代 `calculator.rs` 中原本僅支援膽怯／苦痛糾纏且公式低估一半的 `CURSE_TRIG_RE`：
//! - 涵蓋 TLIDB 全部 7 種基礎詛咒：膽怯、苦痛糾纏、易傷、熾熱、蝕骨之寒、感電、邪惡侵蝕。
//! - 採用 TLIDB 官方數值公式：`基礎承受傷害% = 20.0 + (Lv - 1) × 1.0`（Lv.1 = +20%、Lv.20 = +39%）。
//! - 支援範圍等級（如 `(15–20) 級`）、併列雙詛咒（`苦痛糾纏詛咒和膽怯詛咒`）、
//!   光環型（`周圍 X 公尺/米 敵人受到 N 級...`）、與技能等級加成。
//! - 實施官方詛咒上限：預設 1，可由 `你可以施加 N 個額外詛咒` / `+N 詛咒上限` 擴充；
//!   超過上限時依對當前主技能收益由高至低保留前 N 種，其餘透明記錄於 `dropped_curses`。
//! - 嚴格隔離召喚物專屬觸發，並註記 `敵人受到...且免疫詛咒`（如 `猛襲者的悼言`）。

use super::parse_helpers::normalize_zh_tw;
use super::ElemIdx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 官方 TLIDB 7 種基礎詛咒
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CurseKind {
    /// 膽怯：額外受到擊中傷害
    Timid,
    /// 苦痛糾纏：額外受到持續傷害
    EntanglingPain,
    /// 易傷：額外受到物理傷害（+10% 創傷機率）
    Vulnerability,
    /// 熾熱：額外受到火焰傷害（+10% 點燃機率）
    Blazing,
    /// 蝕骨之寒：額外受到冰冷傷害
    ErodingCold,
    /// 感電：額外受到閃電傷害
    Conductivity,
    /// 邪惡侵蝕：額外受到腐蝕傷害（+10% 凋零機率）
    ErodingEvil,
}

impl CurseKind {
    pub const ALL: [CurseKind; 7] = [
        CurseKind::Timid,
        CurseKind::EntanglingPain,
        CurseKind::Vulnerability,
        CurseKind::Blazing,
        CurseKind::ErodingCold,
        CurseKind::Conductivity,
        CurseKind::ErodingEvil,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            CurseKind::Timid => "膽怯",
            CurseKind::EntanglingPain => "苦痛糾纏",
            CurseKind::Vulnerability => "易傷",
            CurseKind::Blazing => "熾熱",
            CurseKind::ErodingCold => "蝕骨之寒",
            CurseKind::Conductivity => "感電",
            CurseKind::ErodingEvil => "邪惡侵蝕",
        }
    }

    pub fn target_elem(self) -> Option<ElemIdx> {
        match self {
            CurseKind::Vulnerability => Some(ElemIdx::Phys),
            CurseKind::Blazing => Some(ElemIdx::Fire),
            CurseKind::ErodingCold => Some(ElemIdx::Cold),
            CurseKind::Conductivity => Some(ElemIdx::Lightning),
            CurseKind::ErodingEvil => Some(ElemIdx::Erosion),
            CurseKind::Timid | CurseKind::EntanglingPain => None,
        }
    }

    /// TLIDB 官方基礎承受傷害公式：Lv.1 = +20%、Lv.20 = +39%（每級 +1%）
    pub fn base_taken_pct(level: u32) -> f64 {
        let lv = level.max(1);
        20.0 + ((lv - 1) as f64) * 1.0
    }
}

/// 單筆已解析的詛咒條目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedCurse {
    pub kind: CurseKind,
    pub base_level: u32,
    pub effective_level: u32,
    /// 是否為光環型（光環型不吃主動/法術「觸發」技能等級加成）
    pub is_aura: bool,
    pub taken_pct: f64,
    pub source_note: String,
    pub dropped_reason: Option<String>,
}

/// 詛咒評估所需的外部主技能情境
#[derive(Debug, Clone)]
pub struct CurseEvalInput {
    /// 「觸發…」型詛咒吃的技能等級加成（`skill_lv_all + skill_lv_active + skill_lv_spell`）
    pub trigger_skill_lv_bonus: i32,
    pub primary_elem: ElemIdx,
    /// 各元素最終傷害佔比 `[phys, light, cold, fire, ero]`（用於多詛咒超上限優先序）
    pub elem_damage_weights: [f64; 5],
    /// 是否偏持續傷害流派
    pub is_dot_focus: bool,
    /// 主手是否持有雙手武器（供「猛襲者的悼言」等雙手條件詛咒檢查）
    pub is_two_handed: bool,
}

impl Default for CurseEvalInput {
    fn default() -> Self {
        Self {
            trigger_skill_lv_bonus: 0,
            primary_elem: ElemIdx::Fire,
            elem_damage_weights: [0.0, 0.0, 0.0, 1.0, 0.0],
            is_dot_focus: false,
            is_two_handed: false,
        }
    }
}

/// 詛咒系統評估結果
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CurseSystem {
    pub max_curses: usize,
    pub active_curses: Vec<AppliedCurse>,
    pub dropped_curses: Vec<AppliedCurse>,
    pub enemy_immunity_notes: Vec<String>,
}

impl CurseSystem {
    pub fn evaluate(texts: &[String], input: &CurseEvalInput) -> Self {
        let mut extra_limit: usize = 0;
        let mut best_by_kind: BTreeMap<CurseKind, (u32, bool, String)> = BTreeMap::new();
        let mut enemy_immunity_notes: Vec<String> = Vec::new();
        let mut enemy_immune_other_curses = false;
        let mut immune_override_auras: BTreeMap<CurseKind, (u32, String)> = BTreeMap::new();

        for block in texts {
            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let seg_norm = normalize_zh_tw(seg);

                // 條件閘門：「持雙手武器時」（例如猛襲者的悼言）
                if seg_norm.contains("持雙手武器時") && !input.is_two_handed {
                    continue;
                }

                // 詛咒上限加成（排除純「召喚物可以施加」）
                if !is_minion_only_curse_clause(&seg_norm) {
                    extra_limit += parse_extra_curse_limit(&seg_norm);
                }

                // 隔離純召喚物觸發詛咒
                if is_minion_only_curse_clause(&seg_norm) {
                    continue;
                }

                // 敵人免疫詛咒（例如猛襲者的悼言：「持雙手武器時，周圍 15 公尺內敵人受到 25 級膽怯詛咒，且免疫詛咒」）
                let grants_immunity_override =
                    seg_norm.contains("且免疫詛咒") && seg_norm.contains("敵人");
                if grants_immunity_override {
                    enemy_immune_other_curses = true;
                    let note = "猛襲者的悼言：敵人僅受該光環膽怯且免疫其他詛咒".to_string();
                    if !enemy_immunity_notes.contains(&note) {
                        enemy_immunity_notes.push(note);
                    }
                }

                // 解析「觸發…」與「周圍…敵人受到…」詛咒
                for (kind, lv, is_aura) in extract_curses_from_segment(&seg_norm) {
                    let note = if is_aura {
                        format!("光環：{}詛咒 Lv.{}", kind.label_zh(), lv)
                    } else {
                        format!("觸發：{}詛咒 Lv.{}", kind.label_zh(), lv)
                    };
                    if grants_immunity_override && is_aura {
                        immune_override_auras
                            .entry(kind)
                            .and_modify(|prev| {
                                if lv > prev.0 {
                                    *prev = (lv, note.clone());
                                }
                            })
                            .or_insert((lv, note.clone()));
                    }
                    best_by_kind
                        .entry(kind)
                        .and_modify(|prev| {
                            if lv > prev.0 || (lv == prev.0 && !is_aura && prev.1) {
                                *prev = (lv, is_aura, note.clone());
                            }
                        })
                        .or_insert((lv, is_aura, note));
                }
            }
        }

        let max_curses = 1 + extra_limit;
        let mut candidates: Vec<(f64, AppliedCurse)> = Vec::new();

        for (kind, (base_lv, is_aura, source_note)) in best_by_kind {
            let eff_lv = if is_aura {
                base_lv.clamp(1, 60)
            } else {
                ((base_lv as i32) + input.trigger_skill_lv_bonus).clamp(1, 60) as u32
            };
            let taken_pct = CurseKind::base_taken_pct(eff_lv);
            let score = curse_priority_score(kind, taken_pct, input);
            candidates.push((
                score,
                AppliedCurse {
                    kind,
                    base_level: base_lv,
                    effective_level: eff_lv,
                    is_aura,
                    taken_pct,
                    source_note,
                    dropped_reason: None,
                },
            ));
        }

        // 依對主技能的收益權重降序排列，平手時以 kind 順序穩定排序
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.kind.cmp(&b.1.kind)));

        let mut active_curses = Vec::new();
        let mut dropped_curses = Vec::new();
        if enemy_immune_other_curses {
            // 若敵人受「猛襲者的悼言」免疫詛咒，強制僅保留免疫條款本身授予的光環詛咒；
            // 其餘候選詛咒（含更高階觸發型同名詛咒）皆移入 dropped_curses。
            for (kind, (lv, source_note)) in immune_override_auras {
                let eff_lv = lv.clamp(1, 60);
                let taken_pct = CurseKind::base_taken_pct(eff_lv);
                active_curses.push(AppliedCurse {
                    kind,
                    base_level: lv,
                    effective_level: eff_lv,
                    is_aura: true,
                    taken_pct,
                    source_note,
                    dropped_reason: None,
                });
            }
            for (_, mut c) in candidates {
                let is_same_override = active_curses.iter().any(|a| {
                    a.kind == c.kind && a.is_aura == c.is_aura && a.base_level == c.base_level
                });
                if is_same_override {
                    continue;
                }
                c.dropped_reason = Some("敵人免疫其他詛咒（猛襲者的悼言）".to_string());
                dropped_curses.push(c);
            }
        } else {
            for (_, mut c) in candidates {
                if active_curses.len() < max_curses {
                    active_curses.push(c);
                } else {
                    c.dropped_reason = Some(format!("超過詛咒上限（{}）", max_curses));
                    dropped_curses.push(c);
                }
            }
        }

        Self {
            max_curses,
            active_curses,
            dropped_curses,
            enemy_immunity_notes,
        }
    }

    /// 膽怯提供的全域擊中承受傷害加成（%）
    pub fn hit_taken_pct(&self) -> f64 {
        self.active_curses
            .iter()
            .filter(|c| c.kind == CurseKind::Timid)
            .map(|c| c.taken_pct)
            .sum()
    }

    /// 苦痛糾纏提供的持續傷害承受加成（%）
    pub fn dot_taken_pct(&self) -> f64 {
        self.active_curses
            .iter()
            .filter(|c| c.kind == CurseKind::EntanglingPain)
            .map(|c| c.taken_pct)
            .sum()
    }

    /// 單一元素詛咒提供的額外承受傷害（%）
    pub fn elem_taken_pct(&self, elem: ElemIdx) -> f64 {
        self.active_curses
            .iter()
            .filter(|c| c.kind.target_elem() == Some(elem))
            .map(|c| c.taken_pct)
            .sum()
    }

    /// 輸出給右側敵人減益列表的繁體中文說明
    pub fn debuff_notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        for c in &self.active_curses {
            let scope = match c.kind {
                CurseKind::Timid => "承受傷害",
                CurseKind::EntanglingPain => "持續承傷",
                CurseKind::Vulnerability => "物理承傷",
                CurseKind::Blazing => "火焰承傷",
                CurseKind::ErodingCold => "冰冷承傷",
                CurseKind::Conductivity => "閃電承傷",
                CurseKind::ErodingEvil => "腐蝕承傷",
            };
            let lv_txt = if c.effective_level != c.base_level {
                format!("Lv.{}（基礎 Lv.{}）", c.effective_level, c.base_level)
            } else {
                format!("Lv.{}", c.effective_level)
            };
            notes.push(format!(
                "{}詛咒 {} (+{:.1}% {})",
                c.kind.label_zh(),
                lv_txt,
                c.taken_pct,
                scope
            ));
        }
        for c in &self.dropped_curses {
            notes.push(format!(
                "[未生效] {}詛咒 Lv.{}（超過詛咒上限 {}）",
                c.kind.label_zh(),
                c.effective_level,
                self.max_curses
            ));
        }
        notes.extend(self.enemy_immunity_notes.iter().cloned());
        notes
    }
}

fn curse_priority_score(kind: CurseKind, taken_pct: f64, input: &CurseEvalInput) -> f64 {
    match kind {
        CurseKind::Timid => {
            if input.is_dot_focus {
                taken_pct * 0.2
            } else {
                taken_pct * 1.001 // 全域擊中微幅優先於同值單元素
            }
        }
        CurseKind::EntanglingPain => {
            if input.is_dot_focus {
                taken_pct * 1.002
            } else {
                taken_pct * 0.1
            }
        }
        other => {
            let elem = other.target_elem().unwrap_or(input.primary_elem);
            let w = input.elem_damage_weights[elem as usize].max(0.0);
            if w > 0.0 {
                taken_pct * w
            } else if elem == input.primary_elem {
                taken_pct * 0.5
            } else {
                0.0
            }
        }
    }
}

fn is_minion_only_curse_clause(s: &str) -> bool {
    if !s.contains("召喚物") {
        return false;
    }
    if s.contains("你或召喚物") || s.contains("你和召喚物") || s.contains("你與召喚物") {
        return false;
    }
    if let Some(pos) = s.find("召喚物") {
        let prefix = s[..pos].trim();
        if prefix.contains("觸發") || prefix.contains("周圍") {
            return false;
        }
    }
    true
}

fn parse_extra_curse_limit(s: &str) -> usize {
    if !s.contains("詛咒") {
        return 0;
    }
    // 「你可以施加 1 個額外詛咒」
    if let Some(pos) = s.find("你可以施加") {
        let rest = s[pos + "你可以施加".len()..].trim_start();
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<usize>() {
            if rest.contains("額外詛咒") {
                return n;
            }
        }
    }
    // 「+1 詛咒上限」 / 「+1 額外詛咒」
    if let Some(pos) = s.find("詛咒上限") {
        let before = s[..pos].trim_end();
        if let Some(n) = parse_trailing_uint(before) {
            return n;
        }
    }
    0
}

fn parse_trailing_uint(before: &str) -> Option<usize> {
    let trimmed = before.trim_end();
    let mut start = trimmed.len();
    for (idx, ch) in trimmed.char_indices().rev() {
        if ch.is_ascii_digit() {
            start = idx;
        } else {
            break;
        }
    }
    let digits = &trimmed[start..];
    if digits.is_empty() {
        return None;
    }
    digits.parse::<usize>().ok()
}

/// 從單段文字解析所有「觸發 N 級…」或「周圍 X 米/公尺 敵人受到 N 級…」詛咒（支援範圍等級與併列雙詛咒）
fn extract_curses_from_segment(seg: &str) -> Vec<(CurseKind, u32, bool)> {
    let mut out = Vec::new();
    let is_aura = (seg.contains("周圍") && (seg.contains("米") || seg.contains("公尺")))
        || seg.contains("敵人受到");
    let is_trigger = seg.contains("觸發");
    if !is_aura && !is_trigger {
        return out;
    }

    // 處理黏連：「...觸發 20 級膽怯詛咒，冷卻時間為 1 秒召喚物對敵人造成傷害時...」
    let player_seg = if let Some(pos) = seg.find("召喚物") {
        let prefix = seg[..pos].trim();
        if prefix.contains("你或") || prefix.contains("你和") || prefix.contains("你與") {
            seg
        } else if !prefix.is_empty() {
            prefix
        } else {
            return out;
        }
    } else {
        seg
    };

    for (lv_pos, _) in player_seg.match_indices('級') {
        let Some(lv) = parse_level_before(&player_seg[..lv_pos]) else {
            continue;
        };
        let after = &player_seg[lv_pos + '級'.len_utf8()..];
        // 只掃描「級」後面緊鄰的一小段（遇到逗號／分號即止，避免誤跨句）
        let window_end = after
            .find(|c| c == '，' || c == ',' || c == '；' || c == ';' || c == '。')
            .unwrap_or(after.len());
        let window = &after[..window_end];

        for kind in CurseKind::ALL {
            let name = kind.label_zh();
            if window.contains(name) {
                let aura_flag = is_aura && !is_trigger;
                out.push((kind, lv, aura_flag));
            }
        }
    }
    out
}

/// 解析 `級` 前方的等級數字或範圍 `(15–20)`（取平均四捨五入，單值直接回傳）
fn parse_level_before(before: &str) -> Option<u32> {
    let trimmed = before.trim_end();
    if let Some(no_paren) = trimmed.strip_suffix(')') {
        let open = no_paren.rfind('(')?;
        let inner = &no_paren[open + 1..];
        for sep in ['–', '~', '—', '-'] {
            if let Some(pos) = inner.find(sep) {
                let a = inner[..pos].trim().parse::<f64>().ok()?;
                let b = inner[pos + sep.len_utf8()..].trim().parse::<f64>().ok()?;
                return Some(((a + b) * 0.5).round().max(1.0) as u32);
            }
        }
        return inner.trim().parse::<u32>().ok().map(|v| v.max(1));
    }
    parse_trailing_uint(trimmed).map(|v| (v as u32).max(1))
}
