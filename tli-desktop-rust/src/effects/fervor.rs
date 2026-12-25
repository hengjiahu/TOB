//! 戰意（Fervor）領域模型
//!
//! 取代 `calculator.rs` 中原本散落的 4 個 Regex 與脆弱等值比對：
//! - 修正 `破曉` 侵蝕版 `"擁有戰意擁有戰意時，免疫創傷"` 黏連漏判。
//! - 支援固定值覆寫鎖定（`萬夫之勇` 130、`破曉` 60–77、`幻造奇美拉` 詞池 80–90）。
//! - 排除 `召喚物` 專屬戰意縮放詞條。
//! - 無產出手段時強制為 0 點並鎖定 UI 滑桿；一般來源預設 100 點並支援滑桿調整。

use crate::models::ConditionResourceOverrides;
use serde::{Deserialize, Serialize};

/// 結構化戰意動態縮放規則（「每 X 點戰意值，...」）
#[derive(Debug, Clone, PartialEq)]
pub struct FervorScalingRule {
    pub step: f64,
    pub uses_fervor_effect: bool,
    pub effect_text: String,
    pub raw_text: String,
}

/// 戰意系統狀態物件
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FervorSystem {
    /// 是否偵測到真實戰意產出手段（為 false 時滑桿鎖定、戰意強制 0）
    pub has_source: bool,
    /// 若裝備固定戰意詞綴（如萬夫之勇 130、破曉 60–77），滑桿鎖定於此固定值
    pub fixed_rating: Option<f64>,
    /// 戰意效果加成（%）
    pub effect_pct: f64,
    /// 當前生效戰意值
    pub rating: f64,
    pub source_notes: Vec<String>,
    #[serde(skip)]
    pub scaling_rules: Vec<FervorScalingRule>,
}

impl Default for FervorSystem {
    fn default() -> Self {
        Self {
            has_source: false,
            fixed_rating: None,
            effect_pct: 0.0,
            rating: 0.0,
            source_notes: Vec::new(),
            scaling_rules: Vec::new(),
        }
    }
}

impl FervorSystem {
    /// 是否處於「擁有戰意」狀態（`rating > 0.0`）
    pub fn active(&self) -> bool {
        self.has_source && self.rating > 0.0
    }

    /// 戰意效果倍率（`1 + effect_pct / 100`）
    pub fn effect_mult(&self) -> f64 {
        (1.0 + self.effect_pct / 100.0).max(0.0)
    }

    /// 編年史官方規則：每 1 點戰意值 +2% 攻擊與法術暴擊值，乘戰意效果倍率
    pub fn crit_rating_inc_pct(&self) -> f64 {
        if self.active() {
            self.rating * 2.0 * self.effect_mult()
        } else {
            0.0
        }
    }

    /// 統一從全生效文字與滑桿覆寫結算戰意狀態（零 Regex）
    pub fn evaluate(texts: &[String], overrides: &ConditionResourceOverrides) -> Self {
        let mut sys = Self::default();

        for block in texts {
            if block.contains("萬夫之勇") {
                sys.mark_source("萬夫之勇");
                sys.fixed_rating = Some(sys.fixed_rating.map(|p| p.max(130.0)).unwrap_or(130.0));
            }
            if block.contains("[野心]") {
                sys.mark_source("[野心]");
            }

            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }

                // 固定戰意值：「固定擁有 60 點戰意值」或範圍上限 `(60–70)`
                if let Some(fixed) = parse_fixed_fervor(seg) {
                    sys.mark_source(seg);
                    sys.fixed_rating = Some(sys.fixed_rating.map(|p| p.max(fixed)).unwrap_or(fixed));
                }

                // 戰意來源判定（修正破曉侵蝕版「擁有戰意擁有戰意時，免疫創傷」黏連）
                if detect_fervor_source(seg) {
                    sys.mark_source(seg);
                }

                // 戰意效果加成（% 戰意效果）
                sys.effect_pct += scan_fervor_effect_pct(seg);

                // 動態縮放詞條（排除召喚物）
                if !seg.contains("召喚物") {
                    if let Some(rule) = parse_fervor_scaling_rule(seg) {
                        sys.scaling_rules.push(rule);
                    }
                }
            }
        }

        // 依使用者決策：
        // - 無產出手段：強制 0 點
        // - 固定戰意值：鎖定於固定值（滑桿不可拖動）
        // - 一般來源：預設 100 點，允許滑桿在 0..=100 調整
        sys.rating = if !sys.has_source {
            0.0
        } else if let Some(fixed) = sys.fixed_rating {
            fixed.max(0.0)
        } else {
            overrides.fervor_rating.unwrap_or(100.0).clamp(0.0, 100.0)
        };

        sys
    }

    fn mark_source(&mut self, note: &str) {
        self.has_source = true;
        if self.source_notes.len() < 8 && !self.source_notes.iter().any(|n| n == note) {
            self.source_notes.push(note.to_string());
        }
    }
}

fn parse_fixed_fervor(seg: &str) -> Option<f64> {
    let kw = if seg.contains("固定擁有") {
        "固定擁有"
    } else if seg.contains("固定拥有") {
        "固定拥有"
    } else {
        return None;
    };
    let start = seg.find(kw)? + kw.len();
    let rest = &seg[start..];
    if !rest.contains("戰意") && !rest.contains("战意") {
        return None;
    }
    let val = parse_first_or_range_max_num(rest)?;
    Some(val)
}

/// 精準偵測戰意產出（修正「擁有戰意擁有戰意時，免疫創傷」黏連，同時排除純條件詞條）
fn detect_fervor_source(seg: &str) -> bool {
    if seg.contains("失去戰意") || seg.contains("無法獲得戰意") {
        // 排除遊俠悼言等負面敘述（該行另含條件判斷）
        return false;
    }
    if seg.contains("獲得戰意")
        || seg.contains("获得战意")
        || seg.contains("點戰意值")
        || seg.contains("点战意值")
    {
        if seg.contains("獲得") || seg.contains("获得") {
            return true;
        }
    }
    // 若出現「擁有戰意」，檢查至少有一次「擁有戰意」不是緊接「時」或「額外」
    let mut pos = 0;
    while let Some(rel) = seg[pos..].find("擁有戰意").or_else(|| seg[pos..].find("拥有战意")) {
        let abs = pos + rel;
        let kw_len = if seg[abs..].starts_with("擁有戰意") {
            "擁有戰意".len()
        } else {
            "拥有战意".len()
        };
        let after = &seg[abs + kw_len..];
        let is_condition = after.starts_with('時') || after.starts_with('时') || after.starts_with("額外") || after.starts_with("额外");
        let is_prev_cond = seg[..abs].ends_with("固定");
        if !is_condition && !is_prev_cond {
            return true;
        }
        pos = abs + kw_len;
    }
    false
}

fn scan_fervor_effect_pct(seg: &str) -> f64 {
    let mut sum = 0.0_f64;
    let mut pos = 0;
    while let Some(rel) = seg[pos..].find("戰意效果") {
        let abs = pos + rel;
        let before = &seg[..abs];
        if let Some(v) = parse_last_signed_num_before_pct(before) {
            sum += v;
        }
        pos = abs + "戰意效果".len();
    }
    sum
}

fn strip_leading_tag(mut s: &str) -> &str {
    loop {
        let t = s.trim_start();
        if let Some(after) = t.strip_prefix('[') {
            if let Some(end) = after.find(']') {
                s = &after[end + 1..];
                continue;
            }
        }
        if let Some(after) = t.strip_prefix('【') {
            if let Some(end) = after.find('】') {
                s = &after[end + '】'.len_utf8()..];
                continue;
            }
        }
        return t;
    }
}

pub fn parse_fervor_scaling_rule(seg: &str) -> Option<FervorScalingRule> {
    let raw_seg = seg;
    let seg = strip_leading_tag(seg);
    let rest = seg
        .strip_prefix("每擁有")
        .or_else(|| seg.strip_prefix("每拥有"))
        .or_else(|| seg.strip_prefix("每有"))
        .or_else(|| seg.strip_prefix("每"))?;
    let rest = rest.trim_start();
    let (step, after_num) = parse_leading_f64(rest);
    let after_unit = after_num
        .trim_start()
        .strip_prefix('點')
        .or_else(|| after_num.trim_start().strip_prefix('点'))
        .unwrap_or(after_num)
        .trim_start();
    let after_kw = after_unit
        .strip_prefix("戰意值")
        .or_else(|| after_unit.strip_prefix("战意值"))
        .or_else(|| after_unit.strip_prefix("戰意"))
        .or_else(|| after_unit.strip_prefix("战意"))?;
    let eff = after_kw
        .trim_start()
        .strip_prefix('，')
        .or_else(|| after_kw.trim_start().strip_prefix(','))
        .map(|s| s.trim())?;
    if eff.is_empty() {
        return None;
    }
    let uses_fervor_effect =
        seg.contains("戰意效果") || seg.contains("戰意獲得額外基礎效果");
    Some(FervorScalingRule {
        step: step.unwrap_or(1.0).max(1.0),
        uses_fervor_effect,
        effect_text: eff.to_string(),
        raw_text: raw_seg.to_string(),
    })
}

fn parse_first_or_range_max_num(s: &str) -> Option<f64> {
    let s = s.trim_start();
    if let Some(lp) = s.find(|c| c == '(' || c == '（') {
        if !s[..lp].chars().any(|c| c.is_ascii_digit()) {
            if let Some(rp) = s[lp..].find(|c| c == ')' || c == '）') {
                let inner = &s[lp + 1..lp + rp];
                if let Some(last) = inner
                    .split(|c: char| !c.is_ascii_digit() && c != '.')
                    .filter(|p| !p.is_empty())
                    .last()
                {
                    if let Ok(v) = last.parse::<f64>() {
                        return Some(v);
                    }
                }
            }
        }
    }
    parse_leading_f64(s).0
}

fn parse_leading_f64(s: &str) -> (Option<f64>, &str) {
    let s = s.trim_start();
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end > 0 {
        if let Ok(v) = s[..end].parse::<f64>() {
            return (Some(v), &s[end..]);
        }
    }
    (None, s)
}

fn parse_last_signed_num_before_pct(before: &str) -> Option<f64> {
    let pct_pos = before.rfind('%')?;
    let mut s = before[..pct_pos].trim_end();
    if let Some(stripped) = s.strip_suffix(')').or_else(|| s.strip_suffix('）')) {
        s = stripped.trim_end();
    }
    let bytes = s.as_bytes();
    let end = bytes.len();
    let mut start = end;
    while start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        start -= 1;
    }
    if start == end {
        return None;
    }
    if start > 0 && (bytes[start - 1] == b'+' || bytes[start - 1] == b'-') {
        start -= 1;
    }
    s[start..end].parse::<f64>().ok()
}
