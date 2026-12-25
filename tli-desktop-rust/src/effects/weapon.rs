//! 武器本地詞條與主副手連動領域模型（`effects/weapon.rs`）
//!
//! 取代 `calculator.rs` 中重複且脆弱的 18 個武器／主副手 Regex，並修復 Phase 4 審計抓出的高嚴重度 Bug：
//! 1. **新增補齊**：`額外 +(80–90)% 雙手武器基礎傷害`（凶神之手等）、`+(13–16)% 主手武器攻擊速度`、
//!    `主手武器 附加 X - Y 點物理傷害`。
//! 2. **修正誤殺**：移除先前誤殺 `不詳饋贈` 侵蝕上限 `60%` 的 `(v - 60.0).abs() > 0.01` 過濾，
//!    改由明確判斷來源是否為 `[合力]` 核心節點來防重複計數。
//! 3. **單一真相**：統一 `text_has_conspire` 與 `text_has_together`（繁簡相容），消除雙份複製。
//! 4. 支援負數 `額外 -X% 主手/副手武器傷害` 與繁簡 `武器暴擊值/攻擊速度固定為`。

use super::parse_helpers::{parse_flat_damage_range, parse_leading_num_or_range, parse_trailing_pct};
use crate::calculator::ElemIdx;

/// 跨槽位主副手武器連動詞條彙總
#[derive(Debug, Clone, Default)]
pub struct WeaponCrossSlotBonuses {
    pub mainhand_more_pct: f64,
    pub offhand_more_pct: f64,
    pub two_handed_base_more_pct: f64,
    pub offhand_to_final_pct: f64,
    pub mainhand_crit_pct: f64,
    pub mainhand_aspd_pct: f64,
    pub mainhand_added_phys: (f64, f64),
    pub fixed_weapon_speed: Option<f64>,
    pub fixed_weapon_crit: Option<f64>,
    pub has_conspire: bool,
    pub has_together: bool,
}

impl WeaponCrossSlotBonuses {
    pub fn scan(texts: &[String]) -> Self {
        let mut b = Self::default();
        for block in texts {
            if text_has_conspire(block) {
                b.has_conspire = true;
            }
            if text_has_together(block) {
                b.has_together = true;
            }
            let block_has_together = text_has_together(block)
                && (block.contains("合力") || block.contains("core_hunting_297"));
            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let norm = normalize_weapon_text(seg);

                if let Some(v) = parse_fixed_weapon_speed(&norm) {
                    b.fixed_weapon_speed = Some(v);
                }
                if let Some(v) = parse_fixed_weapon_crit(&norm) {
                    b.fixed_weapon_crit = Some(v);
                }

                // 額外 (+/-)X% 主手武器傷害（排除「額外 X% 副手」）
                if let Some(pos) = norm.find("主手武器傷害") {
                    let before = &norm[..pos];
                    if before.contains("額外") {
                        if let Some(v) = parse_trailing_pct(before) {
                            b.mainhand_more_pct += v;
                        }
                    }
                }
                // 額外 (+/-)X% 雙手武器基礎傷害（凶神之手等）
                if let Some(pos) = norm.find("雙手武器基礎傷害") {
                    let before = &norm[..pos];
                    if before.contains("額外") {
                        if let Some(v) = parse_trailing_pct(before) {
                            b.two_handed_base_more_pct += v;
                        }
                    }
                }
                // 額外 (+/-)X% 副手武器基礎傷害
                if let Some(pos) = norm.find("副手武器基礎傷害") {
                    let before = &norm[..pos];
                    if before.contains("額外") {
                        if let Some(v) = parse_trailing_pct(before) {
                            b.offhand_more_pct += v;
                        }
                    }
                }
                // 附加 X% 副手武器傷害至主手武器最終傷害（修正不詳饋贈侵蝕 60% 誤殺，同時防 `[合力]` 同段雙算！）
                if norm.contains("副手武器傷害至主手武器最終傷害") {
                    if let Some(pos) = norm.find("附加") {
                        let after = &norm[pos + "附加".len()..];
                        if let Some((v, rest)) = parse_leading_num_or_range(after) {
                            if rest.trim_start().starts_with('%') {
                                let is_together_60 = block_has_together && (v - 60.0).abs() < 0.01;
                                if !is_together_60 {
                                    b.offhand_to_final_pct += v;
                                }
                            }
                        }
                    }
                }
                // (+/-)X% 主手武器(攻擊)暴擊值
                for kw in ["主手武器攻擊暴擊值", "主手武器暴擊值"] {
                    if let Some(pos) = norm.find(kw) {
                        if let Some(v) = parse_trailing_pct(&norm[..pos]) {
                            b.mainhand_crit_pct += v;
                            break;
                        }
                    }
                }
                // (+/-)X% 主手武器攻擊速度（凶神之手／斷腕／猛襲者的悼言）
                if let Some(pos) = norm.find("主手武器攻擊速度") {
                    if let Some(v) = parse_trailing_pct(&norm[..pos]) {
                        b.mainhand_aspd_pct += v;
                    }
                }
                // 主手武器 附加 X - Y 點物理傷害
                if norm.contains("主手武器") && norm.contains("附加") && norm.contains("物理傷害") {
                    if let Some((mn, mx)) = parse_flat_damage_range(&norm) {
                        b.mainhand_added_phys.0 += mn;
                        b.mainhand_added_phys.1 += mx;
                    }
                }
            }
        }
        b
    }
}

pub fn normalize_weapon_text(s: &str) -> String {
    s.replace("额外", "額外")
        .replace("伤害", "傷害")
        .replace("基础", "基礎")
        .replace("最终", "最終")
        .replace("双手", "雙手")
        .replace("攻击", "攻擊")
        .replace("击", "擊")
        .replace("爆", "暴")
        .replace("为", "為")
        .replace("装备", "裝備")
        .replace("该", "該")
        .replace("闪电", "閃電")
        .replace("腐蚀", "腐蝕")
        .replace("点", "點")
        .replace("构", "構")
        .replace("装", "裝")
}

/// 判斷是否具 `[合謀]`（雙持時附加 100% 副手武器傷害至主手武器基礎傷害）
pub fn text_has_conspire(block: &str) -> bool {
    let n = normalize_weapon_text(block);
    n.contains("合謀")
        || n.contains("合谋")
        || n.contains("附加 100% 副手武器傷害至主手武器基礎傷害")
}

/// 判斷是否具 `[合力]`（雙持時附加 60% 副手武器傷害至主手武器最終傷害）
pub fn text_has_together(block: &str) -> bool {
    let n = normalize_weapon_text(block);
    n.contains("刀鋒行者·合力")
        || n.contains("刀锋行者·合力")
        || n.contains("[合力]")
        || n.contains("【合力】")
        || n.trim() == "合力"
        || n.contains("附加 60% 副手武器傷害至主手武器最終傷害")
}

/// 從武器基底描述解析基礎暴擊值（支援 `500 暴擊值` / `500 Critical Strike Rating`）
pub fn parse_base_weapon_crit(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    for kw in ["暴擊值", "Critical Strike Rating", "critical strike rating"] {
        if let Some(pos) = n.find(kw) {
            let before = n[..pos].trim_end();
            // 若前面緊跟 `%`，屬百分比加成而非基底
            if before.ends_with('%') {
                continue;
            }
            if let Some(v) = super::parse_helpers::parse_trailing_signed_num(before) {
                if v > 0.0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// 從詞條解析「% 該裝備/武器(攻擊)暴擊值」
pub fn parse_local_weapon_crit_pct(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    for kw in [
        "該裝備攻擊暴擊值",
        "該裝備暴擊值",
        "該武器攻擊暴擊值",
        "該武器暴擊值",
    ] {
        if let Some(pos) = n.find(kw) {
            return parse_trailing_pct(&n[..pos]);
        }
    }
    None
}

/// 從武器基底描述解析基礎攻擊速度（支援 `1.5 攻擊速度` / `1.5 Attack Speed`）
pub fn parse_base_weapon_speed(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    for kw in ["攻擊速度", "Attack Speed", "attack speed"] {
        if let Some(pos) = n.find(kw) {
            let before = n[..pos].trim_end();
            if before.ends_with('%') {
                continue;
            }
            if let Some(v) = super::parse_helpers::parse_trailing_signed_num(before) {
                if v > 0.0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// 從詞條解析「% 該裝備/武器攻擊速度」
pub fn parse_local_weapon_speed_pct(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    for kw in ["該裝備攻擊速度", "該武器攻擊速度"] {
        if let Some(pos) = n.find(kw) {
            return parse_trailing_pct(&n[..pos]);
        }
    }
    None
}

/// 解析「武器攻擊速度固定為 X」
pub fn parse_fixed_weapon_speed(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    let pos = n.find("武器攻擊速度固定為")?;
    let after = &n[pos + "武器攻擊速度固定為".len()..];
    parse_leading_num_or_range(after).map(|(v, _)| v)
}

/// 解析「武器暴擊值固定為 X」
pub fn parse_fixed_weapon_crit(text: &str) -> Option<f64> {
    let n = normalize_weapon_text(text);
    let pos = n.find("武器暴擊值固定為")?;
    let after = &n[pos + "武器暴擊值固定為".len()..];
    parse_leading_num_or_range(after).map(|(v, _)| v)
}

/// 解析武器基底／本地點傷：「min - max (該裝備/該武器) 元素傷害」或「該裝備附加 min - max (點) 元素傷害」
pub fn parse_local_weapon_flat_damage(text: &str) -> Option<(ElemIdx, f64, f64)> {
    let n = normalize_weapon_text(text);
    let elem = match_elem(&n)?;
    if n.contains("該裝備附加") || n.contains("該武器附加") {
        let (mn, mx) = parse_flat_damage_range(&n)?;
        return Some((elem, mn, mx));
    }
    // 基底格式：「120 - 180 物理傷害」或「10 - 20 該裝備火焰傷害」
    if n.contains('%') {
        return None;
    }
    for sep in ['-', '–', '~', '—'] {
        if let Some(pos) = n.find(sep) {
            let left = n[..pos].trim_end();
            let right = n[pos + sep.len_utf8()..].trim_start();
            let mn = super::parse_helpers::parse_trailing_signed_num(left)?;
            let (mx, after) = parse_leading_num_or_range(right)?;
            let after_t = after.trim_start();
            let after_no_local = after_t
                .strip_prefix("該裝備")
                .or_else(|| after_t.strip_prefix("該武器"))
                .unwrap_or(after_t)
                .trim_start();
            if after_no_local.contains("傷害") {
                return Some((elem, mn, mx.max(mn)));
            }
        }
    }
    None
}

/// 解析武器本地百分比傷害：「% 該裝備/武器 (物理/元素/火/冰/電/腐蝕)傷害」
/// 回傳 `(元素mask, 百分比)`
pub fn parse_local_weapon_damage_pct(text: &str) -> Option<(u8, f64)> {
    let n = normalize_weapon_text(text);
    for prefix in ["該裝備", "該武器"] {
        if let Some(pos) = n.find(prefix) {
            let after = &n[pos + prefix.len()..];
            if !after.contains("傷害") {
                continue;
            }
            let mask = if after.starts_with("物理傷害") {
                ElemIdx::Phys.bit()
            } else if after.starts_with("火焰傷害") {
                ElemIdx::Fire.bit()
            } else if after.starts_with("冰冷傷害") {
                ElemIdx::Cold.bit()
            } else if after.starts_with("閃電傷害") {
                ElemIdx::Lightning.bit()
            } else if after.starts_with("腐蝕傷害") {
                ElemIdx::Erosion.bit()
            } else if after.starts_with("元素傷害") {
                ElemIdx::Fire.bit() | ElemIdx::Cold.bit() | ElemIdx::Lightning.bit()
            } else {
                continue;
            };
            let v = parse_trailing_pct(&n[..pos])?;
            return Some((mask, v));
        }
    }
    None
}

fn match_elem(n: &str) -> Option<ElemIdx> {
    if n.contains("物理傷害") {
        Some(ElemIdx::Phys)
    } else if n.contains("火焰傷害") {
        Some(ElemIdx::Fire)
    } else if n.contains("冰冷傷害") {
        Some(ElemIdx::Cold)
    } else if n.contains("閃電傷害") {
        Some(ElemIdx::Lightning)
    } else if n.contains("腐蝕傷害") {
        Some(ElemIdx::Erosion)
    } else {
        None
    }
}
