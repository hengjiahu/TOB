//! 三大祝福（聚能／靈動／堅韌祝福）領域模型
//!
//! 取代 `calculator.rs` 中原本散落的 5 個 Regex 與鬆散 `.contains()`：
//! - 嚴格區分「產出手段」vs「層數上限／條件查詢」，無產出手段時強制 0 層並鎖定滑桿。
//! - 修正 `公正預言` 跨上限文案失配，並支援 `公正預言` ＋ `焚燒不完的世界` 獨立轉換加總。
//! - 支援 `任意祝福`、`隨機祝福`、`每擁有 N 層` 與 `最多疊加 M 層` 裁切，並排除 `召喚物`。

use super::BlessingKind;
use crate::models::ConditionResourceOverrides;
use serde::{Deserialize, Serialize};

/// 動態祝福縮放目標
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlessingTarget {
    Single(BlessingKind),
    Any,
}

/// 結構化祝福動態詞條規則（交由 `calculator.rs` 的 `apply_scaled_effect` 結算）
#[derive(Debug, Clone, PartialEq)]
pub enum BlessingScalingRule {
    PerStack {
        target: BlessingTarget,
        step: i32,
        use_cap: bool,
        layer_cap: Option<i32>,
        effect_text: String,
        raw_text: String,
    },
    AtLeast {
        kind: BlessingKind,
        min_stacks: i32,
        effect_text: String,
        raw_text: String,
    },
    AtCap {
        kind: BlessingKind,
        effect_text: String,
        raw_text: String,
    },
}

/// 單一祝福狀態物件
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BlessingState {
    pub kind: BlessingKind,
    /// 是否偵測到真實產出手段（為 false 時滑桿鎖定、層數強制為 0）
    pub has_source: bool,
    pub base_cap: i32,
    pub cap_bonus: i32,
    pub max_stacks: i32,
    pub active_stacks: i32,
    pub source_notes: Vec<String>,
}

impl Default for BlessingState {
    fn default() -> Self {
        Self::new(BlessingKind::Focus)
    }
}

impl BlessingState {
    pub fn new(kind: BlessingKind) -> Self {
        Self {
            kind,
            has_source: false,
            base_cap: 4,
            cap_bonus: 0,
            max_stacks: 4,
            active_stacks: 0,
            source_notes: Vec::new(),
        }
    }

    pub fn is_at_cap(&self) -> bool {
        self.max_stacks > 0 && self.active_stacks >= self.max_stacks
    }
}

/// 完整三大祝福系統
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BlessingSystem {
    pub focus: BlessingState,
    pub agility: BlessingState,
    pub tenacity: BlessingState,
    /// 焚燒不完的世界：對堅韌祝福上限的加成同樣作用於聚能祝福上限
    pub tenacity_cap_to_focus: bool,
    /// 公正預言：對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限
    pub max_agility_or_tenacity_cap_to_focus: bool,
    /// 結構化動態縮放／門檻／滿層規則（不序列化）
    #[serde(skip)]
    pub scaling_rules: Vec<BlessingScalingRule>,
}

impl Default for BlessingSystem {
    fn default() -> Self {
        Self {
            focus: BlessingState::new(BlessingKind::Focus),
            agility: BlessingState::new(BlessingKind::Agility),
            tenacity: BlessingState::new(BlessingKind::Tenacity),
            tenacity_cap_to_focus: false,
            max_agility_or_tenacity_cap_to_focus: false,
            scaling_rules: Vec::new(),
        }
    }
}

impl BlessingSystem {
    pub fn state(&self, kind: BlessingKind) -> &BlessingState {
        match kind {
            BlessingKind::Focus => &self.focus,
            BlessingKind::Agility => &self.agility,
            BlessingKind::Tenacity => &self.tenacity,
        }
    }

    fn state_mut(&mut self, kind: BlessingKind) -> &mut BlessingState {
        match kind {
            BlessingKind::Focus => &mut self.focus,
            BlessingKind::Agility => &mut self.agility,
            BlessingKind::Tenacity => &mut self.tenacity,
        }
    }

    /// 三種祝福目前生效總層數（供「每擁有 1 層任意祝福」使用）
    pub fn any_active_stacks(&self) -> i32 {
        self.focus.active_stacks + self.agility.active_stacks + self.tenacity.active_stacks
    }

    /// 聚能祝福基礎效益：每層額外 +5% 傷害
    pub fn focus_more_dmg_pct(&self) -> f64 {
        (self.focus.active_stacks as f64) * 5.0
    }

    /// 靈動祝福基礎效益：每層 +4% 攻擊與施法速度
    pub fn agility_speed_inc_pct(&self) -> f64 {
        (self.agility.active_stacks as f64) * 4.0
    }

    /// 靈動祝福基礎效益：每層額外 +2% 傷害
    pub fn agility_more_dmg_pct(&self) -> f64 {
        (self.agility.active_stacks as f64) * 2.0
    }

    /// 堅韌祝福基礎效益：每層額外 -4% 受到的傷害（疊乘）
    pub fn tenacity_dr_factor(&self) -> f64 {
        0.96_f64.powi(self.tenacity.active_stacks)
    }

    /// 統一從全生效文字與滑桿覆寫結算三大祝福狀態（零 Regex）
    pub fn evaluate(texts: &[String], overrides: &ConditionResourceOverrides) -> Self {
        let mut sys = Self::default();
        let mut raw_focus_cap_bonus: i32 = 0;
        let mut raw_agility_cap_bonus: i32 = 0;
        let mut raw_tenacity_cap_bonus: i32 = 0;

        for block in texts {
            // 跨上限連動偵測（支援公正預言編年史原文與舊版寫法）
            if block.contains("對堅韌祝福的層數上限加成同樣作用於聚能祝福")
                || block.contains("對堅韌祝福的上限加成同樣作用於聚能祝福")
            {
                sys.tenacity_cap_to_focus = true;
            }
            if block.contains("對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限")
                || block.contains(
                    "對靈動祝福或堅韌祝福層數上限加成的最大值同樣作用於對聚能祝福層數上限的加成",
                )
            {
                sys.max_agility_or_tenacity_cap_to_focus = true;
            }

            // 英雄特性 `眾神之偉智` 每 2 秒依序獲得三種祝福
            if block.contains("眾神之偉智") && !block.contains("神示的所在") {
                for kind in [BlessingKind::Focus, BlessingKind::Agility, BlessingKind::Tenacity] {
                    mark_source(&mut sys, kind, "眾神之偉智");
                }
            }

            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() || seg.contains("召喚物") {
                    continue;
                }

                // 1. 掃描上限加成（支援單行多個，如「+1 堅韌祝福層數上限 +1 聚能祝福層數上限 +1 靈動祝福層數上限」）
                let (df, da, dt) = scan_blessing_cap_bonuses(seg);
                raw_focus_cap_bonus += df;
                raw_agility_cap_bonus += da;
                raw_tenacity_cap_bonus += dt;

                // 2. 嚴格判定產出手段（絕不將「每有」「層數上限」「達到上限」「至少擁有」誤認為產出！）
                for kind in detect_blessing_sources_in_segment(seg) {
                    mark_source(&mut sys, kind, seg);
                }

                // 3. 解析動態縮放／門檻／滿層規則
                if let Some(rule) = parse_blessing_scaling_rule(seg) {
                    sys.scaling_rules.push(rule);
                }
            }
        }

        // 依使用者決策：`焚燒不完的世界` 與 `公正預言` 各自獨立轉換並加總至聚能祝福上限
        let mut focus_extra_from_links = 0_i32;
        if sys.tenacity_cap_to_focus {
            focus_extra_from_links += raw_tenacity_cap_bonus.max(0);
        }
        if sys.max_agility_or_tenacity_cap_to_focus {
            focus_extra_from_links += raw_agility_cap_bonus.max(raw_tenacity_cap_bonus).max(0);
        }

        sys.focus.cap_bonus = raw_focus_cap_bonus + focus_extra_from_links;
        sys.agility.cap_bonus = raw_agility_cap_bonus;
        sys.tenacity.cap_bonus = raw_tenacity_cap_bonus;

        sys.focus.max_stacks = (sys.focus.base_cap + sys.focus.cap_bonus).max(0);
        sys.agility.max_stacks = (sys.agility.base_cap + sys.agility.cap_bonus).max(0);
        sys.tenacity.max_stacks = (sys.tenacity.base_cap + sys.tenacity.cap_bonus).max(0);

        // 套用滑桿覆寫（無產出手段時強制為 0）
        for (st, ov) in [
            (&mut sys.focus, overrides.focus_blessing_stacks),
            (&mut sys.agility, overrides.agility_blessing_stacks),
            (&mut sys.tenacity, overrides.tenacity_blessing_stacks),
        ] {
            if st.has_source && st.max_stacks > 0 {
                st.active_stacks = ov.unwrap_or(st.max_stacks).clamp(0, st.max_stacks);
            } else {
                st.active_stacks = 0;
            }
        }

        sys
    }
}

fn mark_source(sys: &mut BlessingSystem, kind: BlessingKind, note: &str) {
    let st = sys.state_mut(kind);
    st.has_source = true;
    if st.source_notes.len() < 8 && !st.source_notes.iter().any(|n| n == note) {
        st.source_notes.push(note.to_string());
    }
}

fn match_blessing_kind_name(s: &str) -> Option<(BlessingKind, usize)> {
    for (kw, kind) in [
        ("聚能祝福", BlessingKind::Focus),
        ("靈動祝福", BlessingKind::Agility),
        ("灵动祝福", BlessingKind::Agility),
        ("堅韌祝福", BlessingKind::Tenacity),
        ("坚韧祝福", BlessingKind::Tenacity),
    ] {
        if s.starts_with(kw) {
            return Some((kind, kw.len()));
        }
    }
    None
}

/// 掃描單段文字中所有的 `[+-]?N (聚能|靈動|堅韌)祝福(層數)?上限`
fn scan_blessing_cap_bonuses(seg: &str) -> (i32, i32, i32) {
    let mut df = 0_i32;
    let mut da = 0_i32;
    let mut dt = 0_i32;

    let mut search = 0;
    while let Some(rel) = seg[search..].find("祝福") {
        let bless_pos = search + rel;
        let after_bless = &seg[bless_pos + "祝福".len()..];
        let is_cap = after_bless.starts_with("層數上限")
            || after_bless.starts_with("层数上限")
            || after_bless.starts_with("上限");
        if is_cap {
            let kind = if seg[..bless_pos].ends_with("聚能") {
                Some(BlessingKind::Focus)
            } else if seg[..bless_pos].ends_with("靈動") || seg[..bless_pos].ends_with("灵动") {
                Some(BlessingKind::Agility)
            } else if seg[..bless_pos].ends_with("堅韌") || seg[..bless_pos].ends_with("坚韧") {
                Some(BlessingKind::Tenacity)
            } else {
                None
            };
            if let Some(k) = kind {
                let kind_len = "聚能".len();
                if bless_pos >= kind_len {
                    let before_kind = seg[..bless_pos - kind_len].trim_end();
                    if let Some(delta) = parse_trailing_signed_int(before_kind) {
                        match k {
                            BlessingKind::Focus => df += delta,
                            BlessingKind::Agility => da += delta,
                            BlessingKind::Tenacity => dt += delta,
                        }
                    }
                }
            }
        }
        search = bless_pos + "祝福".len();
    }
    (df, da, dt)
}

/// 嚴格判斷一段文字是否包含真實祝福「產出手段」
fn detect_blessing_sources_in_segment(seg: &str) -> Vec<BlessingKind> {
    let mut out = Vec::new();
    // 排除明確的消耗／上限／條件查詢句型（不代表獲得手段）
    if seg.contains("無法獲得") || seg.contains("無法擁有") || seg.contains("失去") {
        return out;
    }
    // 條件前綴如「至少擁有 8 層聚能祝福時」「每擁有 1 層聚能祝福」「聚能祝福達到上限時」並非產出手段
    let has_gain_verb = seg.contains("獲得")
        || seg.contains("获得")
        || seg.contains("獲聚能")
        || (seg.contains("擁有") && !seg.contains("每擁有") && !seg.contains("至少擁有") && !seg.contains("擁有時"))
        || (seg.contains("拥有") && !seg.contains("每拥有") && !seg.contains("至少拥有") && !seg.contains("拥有时"));

    if !has_gain_verb {
        return out;
    }
    // 若「獲得」之後是「隨機祝福」或「所有祝福」，三種皆有產出
    if let Some(gp) = seg.find("獲得").or_else(|| seg.find("获得")) {
        let after = &seg[gp..];
        // 避免「至少擁有…時，獲得 +10% 傷害」這類把祝福名寫在前面的條件詞誤認成獲得祝福
        if after.contains("隨機祝福")
            || after.contains("随机祝福")
            || after.contains("所有祝福")
            || after.contains("所有類型的祝福")
        {
            return vec![BlessingKind::Focus, BlessingKind::Agility, BlessingKind::Tenacity];
        }
        if after.contains("聚能祝福") || after.contains("獲聚能") {
            out.push(BlessingKind::Focus);
        }
        if after.contains("靈動祝福") || after.contains("灵动祝福") {
            out.push(BlessingKind::Agility);
        }
        if after.contains("堅韌祝福") || after.contains("坚韧祝福") {
            out.push(BlessingKind::Tenacity);
        }
    } else if seg.contains("所有祝福") || seg.contains("隨機祝福") {
        return vec![BlessingKind::Focus, BlessingKind::Agility, BlessingKind::Tenacity];
    }
    out
}

/// 剝離神格石板前綴標籤（如 `[勇者] `、`【巨力之神·...】`）以便精準解析句首條件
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

/// 解析「每擁有 N 層 X 祝福」「至少擁有 N 層 X 祝福時」「X 祝福達到上限時」
pub fn parse_blessing_scaling_rule(seg: &str) -> Option<BlessingScalingRule> {
    let raw_seg = seg;
    let seg = strip_leading_tag(seg);
    // 1. 「每(擁有|有) N 層(聚能|靈動|堅韌|任意)祝福(上限)?，effect」
    let per_prefix = if seg.starts_with("每擁有") || seg.starts_with("每拥有") {
        Some(&seg["每擁有".len()..])
    } else if seg.starts_with("每有") {
        Some(&seg["每有".len()..])
    } else {
        None
    };
    if let Some(rest) = per_prefix {
        let (step, after_num) = parse_optional_leading_int(rest.trim_start(), 1);
        let after_unit = after_num
            .trim_start()
            .strip_prefix('層')
            .or_else(|| after_num.trim_start().strip_prefix('层'))
            .unwrap_or(after_num)
            .trim_start();

        let (target, after_target) = if let Some(t) = after_unit.strip_prefix("任意祝福") {
            (Some(BlessingTarget::Any), t)
        } else if let Some((k, len)) = match_blessing_kind_name(after_unit) {
            (Some(BlessingTarget::Single(k)), &after_unit[len..])
        } else {
            (None, after_unit)
        };
        if let Some(target) = target {
            let mut rest2 = after_target.trim_start();
            let use_cap = if let Some(r) = rest2.strip_prefix("上限") {
                rest2 = r.trim_start();
                true
            } else {
                false
            };
            let rest2 = rest2
                .strip_prefix('，')
                .or_else(|| rest2.strip_prefix(','))
                .map(|s| s.trim())?;
            if !rest2.is_empty() {
                let layer_cap = extract_layer_cap(rest2);
                return Some(BlessingScalingRule::PerStack {
                    target,
                    step: step.max(1),
                    use_cap,
                    layer_cap,
                    effect_text: rest2.to_string(),
                    raw_text: raw_seg.to_string(),
                });
            }
        }
    }

    // 2. 「至少擁有 N 層 X 祝福時，effect」
    if let Some(rest) = seg
        .strip_prefix("至少擁有")
        .or_else(|| seg.strip_prefix("至少拥有"))
    {
        let (min_stacks, after_num) = parse_optional_leading_int(rest.trim_start(), 1);
        let after_unit = after_num
            .trim_start()
            .strip_prefix('層')
            .or_else(|| after_num.trim_start().strip_prefix('层'))
            .unwrap_or(after_num)
            .trim_start();
        if let Some((kind, len)) = match_blessing_kind_name(after_unit) {
            let after_kind = after_unit[len..].trim_start();
            let after_time = after_kind
                .strip_prefix("時")
                .or_else(|| after_kind.strip_prefix("时"))
                .unwrap_or(after_kind)
                .trim_start();
            if let Some(eff) = after_time
                .strip_prefix('，')
                .or_else(|| after_time.strip_prefix(','))
                .map(|s| s.trim())
            {
                if !eff.is_empty() {
                    return Some(BlessingScalingRule::AtLeast {
                        kind,
                        min_stacks,
                        effect_text: eff.to_string(),
                        raw_text: raw_seg.to_string(),
                    });
                }
            }
        }
    }

    // 3. 「X 祝福達到上限時，effect」
    if let Some((kind, len)) = match_blessing_kind_name(seg) {
        let rest = seg[len..].trim_start();
        if let Some(after_cap) = rest
            .strip_prefix("達到上限時")
            .or_else(|| rest.strip_prefix("达到上限时"))
        {
            if let Some(eff) = after_cap
                .trim_start()
                .strip_prefix('，')
                .or_else(|| after_cap.trim_start().strip_prefix(','))
                .map(|s| s.trim())
            {
                if !eff.is_empty() {
                    return Some(BlessingScalingRule::AtCap {
                        kind,
                        effect_text: eff.to_string(),
                        raw_text: raw_seg.to_string(),
                    });
                }
            }
        }
    }

    None
}

fn extract_layer_cap(s: &str) -> Option<i32> {
    for kw in ["最多疊加", "最多叠加", "上限"] {
        if let Some(pos) = s.find(kw) {
            let rest = s[pos + kw.len()..].trim_start();
            let mut num = String::new();
            for ch in rest.chars() {
                if ch.is_ascii_digit() {
                    num.push(ch);
                } else {
                    break;
                }
            }
            if let Ok(v) = num.parse::<i32>() {
                let tail = rest[num.len()..].trim_start();
                if tail.starts_with('層') || tail.starts_with('层') || tail.starts_with('次') {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn parse_optional_leading_int(s: &str, default_val: i32) -> (i32, &str) {
    if let Some(rest) = s.strip_prefix('一') {
        return (1, rest);
    }
    let mut end = 0;
    for (idx, ch) in s.char_indices() {
        if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end > 0 {
        if let Ok(v) = s[..end].parse::<i32>() {
            return (v, &s[end..]);
        }
    }
    (default_val, s)
}

fn parse_trailing_signed_int(s: &str) -> Option<i32> {
    let mut s = s.trim_end();
    if let Some(stripped) = s.strip_suffix(')').or_else(|| s.strip_suffix('）')) {
        s = stripped.trim_end();
    }
    let bytes = s.as_bytes();
    let end = bytes.len();
    let mut start = end;
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    if start == end {
        return None;
    }
    if start > 0 && (bytes[start - 1] == b'+' || bytes[start - 1] == b'-') {
        start -= 1;
    }
    s[start..end].parse::<i32>().ok()
}

/// 供 TLIDB 覆蓋率守護測試分類單筆祝福相關文字
pub fn is_blessing_text_recognized(raw: &str) -> bool {
    if raw.contains("對堅韌祝福的層數上限加成同樣作用於聚能祝福")
        || raw.contains("對靈動或堅韌祝福上限加成的最大值同樣作用於聚能祝福上限")
        || raw.contains("眾神之偉智")
        || raw.contains("啟示預言")
    {
        return true;
    }
    for seg in raw.split(|c| c == '；' || c == ';' || c == '\n') {
        let seg = seg.trim();
        let (df, da, dt) = scan_blessing_cap_bonuses(seg);
        if df != 0 || da != 0 || dt != 0 {
            return true;
        }
        if !detect_blessing_sources_in_segment(seg).is_empty() {
            return true;
        }
        if parse_blessing_scaling_rule(seg).is_some() {
            return true;
        }
    }
    false
}
