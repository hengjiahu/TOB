//! 光環與魔力封印領域模型（`effects/aura.rs`）
//!
//! 取代 `calculator.rs` 中 5 個光環／封印 Regex（行 5031, 5035, 5039, 5111, 5201），並修復 Phase 4 審計抓出的重大落差：
//! - 校準 `精密 律己`：`+35% 魔力封印補償；額外 -19% 光環效果`（修正舊版硬寫 `+14%` 差 21% 的 Bug）。
//! - 校準 `精密 多則能成`：`+6% 光環效果，上限 5 層`（修正舊版 `+7%`）。
//! - 新增 `巫妖的悼言` 動態光環效果（`每裝備 1 個非專屬輔助技能 +2% 光環效果，上限 50%`）。
//! - 新增高塔序列特定光環魔力封印補償（`額外 -20%/-30% <光環名>魔力封印補償`）。
//! - 修正 `GRANTED_AURA_RE`：支援缺「你」字（`盤根`）、排除靈藥技能（`鋼鐵先鋒的悼言`）與條件詞條護欄。
//! - 修正 `封印 (1–5)% 最大魔力` 範圍數值解析。
//! - 修正 `scale_aura_text` 過度縮放（絕不將秒數、米數、層數、上限值一併乘上光環倍率）。

use super::parse_helpers::{parse_leading_num_or_range, parse_trailing_pct};
use std::collections::HashMap;

/// `每 +X% 魔力封印補償, +Y% 光環效果`（獨行者之靴）
pub fn parse_comp_to_aura_ratio(text: &str) -> Option<(f64, f64)> {
    let n = text
        .replace("补偿", "補償")
        .replace("环", "環")
        .replace('，', ",");
    let pos = n.find("魔力封印補償")?;
    let before_comp = &n[..pos];
    let after_comp = &n[pos + "魔力封印補償".len()..];
    if !after_comp.contains("光環效果") {
        return None;
    }
    let x = parse_trailing_pct(before_comp)?;
    let comma = after_comp.find(',')?;
    let aura_pos = after_comp.find("光環效果")?;
    if aura_pos <= comma {
        return None;
    }
    let y = parse_trailing_pct(&after_comp[comma + 1..aura_pos])?;
    if x > 0.0 {
        Some((x, y))
    } else {
        None
    }
}

/// 掃描特定光環效果加成（`+X% <光環名>光環效果`）
pub fn scan_specific_aura_effects(text: &str, out: &mut HashMap<String, f64>) {
    let n = text
        .replace("环", "環")
        .replace("额外", "額外");
    for seg in n.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
        let s = seg.trim();
        if s.contains("魔力封印補償") {
            continue;
        }
        if let Some(pos) = s.find("光環效果") {
            let before = &s[..pos];
            // 排除單純「+X% 光環效果」（無特定光環名）
            if let Some(pct_idx) = before.rfind('%') {
                let raw_name = before[pct_idx + 1..]
                    .trim()
                    .trim_end_matches('的')
                    .trim();
                let name_len = raw_name.chars().count();
                if (2..=8).contains(&name_len)
                    && !raw_name.contains("額外")
                    && !raw_name.contains("每")
                    && !raw_name.contains("上限")
                    && !raw_name.contains("所有")
                {
                    if let Some(v) = parse_trailing_pct(&before[..pct_idx + 1]) {
                        *out.entry(raw_name.to_string()).or_insert(0.0) += v;
                    }
                }
            }
        }
    }
}

/// 掃描高塔序列「特定光環魔力封印補償」（例如 `額外 -20% 狂猛魔力封印補償`）
pub fn scan_specific_aura_seal_comp(text: &str, out: &mut HashMap<String, f64>) {
    let n = text
        .replace("补偿", "補償")
        .replace("额外", "額外");
    for seg in n.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
        let s = seg.trim();
        if let Some(pos) = s.find("魔力封印補償") {
            let before = &s[..pos];
            if let Some(pct_idx) = before.rfind('%') {
                let name = before[pct_idx + 1..].trim();
                let name_len = name.chars().count();
                if (2..=8).contains(&name_len) {
                    if let Some(v) = parse_trailing_pct(&before[..pct_idx + 1]) {
                        *out.entry(name.to_string()).or_insert(0.0) += v;
                    }
                }
            }
        }
    }
}

/// 判斷是否為 `巫妖的悼言`：「每裝備 1 個非專屬輔助技能 +2% 光環效果（上限 50%）」
pub fn is_lich_dirge_aura_bonus(text: &str) -> bool {
    text.contains("巫妖的悼言") || text.contains("每裝備 1 個非專屬輔助技能")
}

/// 解析「(你)擁有 (X–Y) 級 (精密 )<技能名>」（取代 `GRANTED_AURA_RE`）
/// - 修正缺「你」字（如 `盤根`：`靜止時，擁有 25 級精密 再生`）
/// - 排除靈藥名稱（避免誤將 `鋼鐵先鋒的悼言` 疾速滴露／抵抗滴露當光環查表）
pub fn extract_granted_auras(text: &str) -> Vec<(String, u32, bool)> {
    let mut out = Vec::new();
    let n = text
        .replace("拥有", "擁有")
        .replace("级", "級");
    for raw_seg in n.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
        let seg = raw_seg.trim();
        if seg.is_empty() {
            continue;
        }
        // 標註是否附帶前置條件（如「非滿魔時」「滿魔時」「靜止時」），保留由呼叫端判斷或記錄
        let is_conditional = seg.contains("非滿魔時")
            || seg.contains("滿魔時")
            || seg.contains("靜止時")
            || seg.contains("低血時");

        let after_own = if let Some(p) = seg.find("你擁有") {
            &seg[p + "你擁有".len()..]
        } else if let Some(p) = seg.find("擁有") {
            &seg[p + "擁有".len()..]
        } else {
            continue;
        };
        let rest = after_own.trim_start();
        let Some((lv_f, after_lv)) = parse_leading_num_or_range(rest) else {
            continue;
        };
        let lv = lv_f.round().clamp(1.0, 60.0) as u32;
        let mut after_unit = after_lv.trim_start();
        if let Some(s) = after_unit.strip_prefix('級') {
            after_unit = s.trim_start();
        } else {
            continue;
        }
        // 排除祝福／戰意／滴露／狀態名稱
        if after_unit.is_empty() {
            continue;
        }
        let is_precise = after_unit.starts_with("精密");
        let name_raw = if is_precise {
            let body = after_unit["精密".len()..].trim_start();
            let first = body.split_whitespace().next().unwrap_or("");
            if first.is_empty() {
                continue;
            }
            format!("精密 {}", first)
        } else {
            after_unit.split_whitespace().next().unwrap_or("").to_string()
        };
        // 排除靈藥（滴露）與無效字尾
        if name_raw.is_empty() || name_raw.contains("滴露") || name_raw.contains("和") {
            continue;
        }
        out.push((name_raw, lv, is_conditional));
    }
    out
}

/// 解析「封印 (1–5)% 最大魔力」（取代 `GEAR_SEAL_MANA_RE`，支援範圍數值）
pub fn scan_sealed_mana_pct(text: &str) -> f64 {
    let mut sum = 0.0;
    for seg in text.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
        let s = seg.trim();
        if s.contains("每封印") || s.contains("封印補償") || s.contains("魔力封印補償") {
            continue;
        }
        if let Some(pos) = s.find("封印") {
            let after = &s[pos + "封印".len()..];
            if let Some((v, rest)) = parse_leading_num_or_range(after) {
                let r = rest.trim_start();
                if let Some(after_pct) = r.strip_prefix('%') {
                    if after_pct.trim_start().starts_with("最大魔力") {
                        sum += v.max(0.0);
                    }
                }
            }
        }
    }
    sum
}

/// 解析「輔助技能魔力倍率固定為 X%」（取代 `FIXED_SUP_MANA_RE`）
pub fn parse_fixed_support_mana_mult_pct(text: &str) -> Option<f64> {
    let n = text.replace("辅助", "輔助").replace("为", "為");
    let pos = n.find("輔助技能魔力倍率固定為")?;
    let after = &n[pos + "輔助技能魔力倍率固定為".len()..];
    let (v, rest) = parse_leading_num_or_range(after)?;
    if rest.trim_start().starts_with('%') {
        Some(v)
    } else {
        None
    }
}

/// 安全的 `scale_aura_text`：僅縮放增益數值本身，絕不將秒數、米數、上限層數、技能等級誤乘光環倍率！
pub fn scale_aura_stat_numbers(text: &str, mult: f64) -> String {
    if (mult - 1.0).abs() < 1e-4 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut idx = 0usize;
    let bytes = text.as_bytes();
    while idx < bytes.len() {
        let Some(ch) = text[idx..].chars().next() else {
            break;
        };
        if ch.is_ascii_digit() {
            let start = idx;
            let mut end = idx;
            let mut seen_dot = false;
            while end < bytes.len() {
                let Some(c) = text[end..].chars().next() else {
                    break;
                };
                if c.is_ascii_digit() {
                    end += c.len_utf8();
                } else if c == '.' && !seen_dot {
                    seen_dot = true;
                    end += c.len_utf8();
                } else {
                    break;
                }
            }
            let num_str = &text[start..end];
            let after = text[end..].trim_start();
            let before = text[..start].trim_end();
            // 排除時間、距離、層數、等級、上限數字與每 X 單位前置條件
            let is_non_scalable_unit = after.starts_with('秒')
                || after.starts_with('米')
                || after.starts_with("公尺")
                || after.starts_with('層')
                || after.starts_with('次')
                || after.starts_with('級')
                || after.starts_with("等級")
                || before.ends_with("上限")
                || before.ends_with("最多")
                || before.ends_with("最高")
                || before.ends_with("至多")
                || before.ends_with("間隔")
                || before.ends_with("持續")
                || before.ends_with("周圍")
                || before.ends_with("每")
                || before.ends_with("Lv.");
            if !is_non_scalable_unit {
                if let Ok(val) = num_str.parse::<f64>() {
                    let scaled = val * mult;
                    if num_str.contains('.') || (scaled - scaled.round()).abs() > 0.05 {
                        out.push_str(&format!("{:.1}", scaled));
                    } else {
                        out.push_str(&format!("{:.0}", scaled));
                    }
                    idx = end;
                    continue;
                }
            }
            out.push_str(num_str);
            idx = end;
        } else {
            out.push(ch);
            idx += ch.len_utf8();
        }
    }
    out
}
