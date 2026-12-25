//! 法術迸發與魷型大爆發領域模型（`effects/spell_burst.rs`）
//!
//! 取代 `calculator.rs` 中 7 個迸發相關 Regex（行 7369, 7418, 7422, 7426, 7587, 7653, 7657），並修復：
//! - 修正 `auto_spell_burst` 的 `else if` 遮蔽無條件迸發（如凝河＋放逐：迸發共存）。
//! - 修正 `SOLID_RIVER_RE` 改吃總充能速度（含 More，而不僅 `sb_charge_inc_pct`），並保障安全上限。
//! - 支援繁簡與 `(a–b)` 範圍數值。

use super::parse_helpers::{parse_leading_num_or_range, parse_trailing_pct, parse_value_cap};

/// `移動速度不高於基礎值的 X% 時，法術迸發上限 +N`（冰海漣漪）
pub fn parse_ms_cap_spell_burst_bonus(text: &str) -> Option<(f64, i32)> {
    let n = normalize_sb_text(text);
    let pos = n.find("移動速度不高於基礎值的")?;
    let after = &n[pos + "移動速度不高於基礎值的".len()..];
    let (ms_pct, rest) = parse_leading_num_or_range(after)?;
    if !rest.trim_start().starts_with('%') {
        return None;
    }
    let cap_pos = n.find("法術迸發上限")?;
    let after_cap = &n[cap_pos + "法術迸發上限".len()..];
    let (bonus, _) = parse_leading_num_or_range(after_cap.trim_start())?;
    Some((ms_pct, bonus.round() as i32))
}

/// 掃描魷型大爆發效果加成（`+X% 魷型大爆發效果`）
pub fn scan_squidnova_effect_pct(text: &str) -> f64 {
    let n = normalize_sb_text(text);
    let mut sum = 0.0;
    for (pos, _) in n.match_indices("魷型大爆發效果") {
        if let Some(v) = parse_trailing_pct(&n[..pos]) {
            sum += v;
        }
    }
    sum
}

/// 掃描「擁有魷型大爆發時，額外 +X% 法術傷害」
pub fn scan_squidnova_more_dmg_pct(text: &str) -> f64 {
    let n = normalize_sb_text(text);
    if !n.contains("擁有魷型大爆發時") || !n.contains("法術傷害") {
        return 0.0;
    }
    let mut sum = 0.0;
    for (pos, _) in n.match_indices("法術傷害") {
        let before = &n[..pos];
        if before.contains("額外") {
            if let Some(v) = parse_trailing_pct(before) {
                sum += v;
            }
        }
    }
    sum
}

/// 掃描「擁有魷型大爆發時，法術迸發上限 +N」
pub fn scan_squidnova_cap_bonus(text: &str) -> i32 {
    let n = normalize_sb_text(text);
    if !n.contains("擁有魷型大爆發時") {
        return 0;
    }
    let mut sum = 0;
    for (pos, _) in n.match_indices("法術迸發上限") {
        let after = &n[pos + "法術迸發上限".len()..];
        if let Some((v, _)) = parse_leading_num_or_range(after.trim_start()) {
            sum += v.round() as i32;
        }
    }
    sum
}

/// 解析凝河自動迸發門檻：`迸發充能恢復速度不低於基礎值的 X%`
pub fn parse_solid_river_threshold_pct(text: &str) -> Option<f64> {
    let n = normalize_sb_text(text);
    let pos = n.find("迸發充能恢復速度不低於基礎值的")?;
    let after = &n[pos + "迸發充能恢復速度不低於基礎值的".len()..];
    let (v, rest) = parse_leading_num_or_range(after)?;
    if rest.trim_start().starts_with('%') {
        Some(v)
    } else {
        None
    }
}

/// 解析「每有 1 層法術迸發上限，(額外) +X% (法術傷害/傷害/技能範圍/投射物速度/移動速度)，最多 +Y%」
#[derive(Debug, Clone)]
pub struct PerSbMaxRule {
    pub is_more: bool,
    pub per_stack_pct: f64,
    pub target: PerSbMaxTarget,
    pub cap_pct: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerSbMaxTarget {
    SpellDamage,
    AllDamage,
    SkillArea,
    ProjSpeed,
    MoveSpeed,
}

pub fn scan_per_sb_max_rules(text: &str) -> Vec<PerSbMaxRule> {
    let mut out = Vec::new();
    let n = normalize_sb_text(text);
    for seg in n.split(|c| c == '；' || c == ';' || c == '\n') {
        let s = seg.trim();
        let Some(pos) = s.find("每有1層法術迸發上限") else {
            // 相容空白版 `每有 1 層法術迸發上限`
            if let Some(sp_pos) = s.find("每有 1 層法術迸發上限") {
                if let Some(r) = parse_per_sb_max_body(&s[sp_pos + "每有 1 層法術迸發上限".len()..]) {
                    out.push(r);
                }
            }
            continue;
        };
        if let Some(r) = parse_per_sb_max_body(&s[pos + "每有1層法術迸發上限".len()..]) {
            out.push(r);
        }
    }
    out
}

fn parse_per_sb_max_body(body_raw: &str) -> Option<PerSbMaxRule> {
    let body = body_raw.trim_start_matches(|c| c == '，' || c == ',' || c == ' ');
    let is_more = body.contains("額外");
    let target = if body.contains("法術傷害") {
        PerSbMaxTarget::SpellDamage
    } else if body.contains("技能範圍") {
        PerSbMaxTarget::SkillArea
    } else if body.contains("投射物速度") {
        PerSbMaxTarget::ProjSpeed
    } else if body.contains("移動速度") {
        PerSbMaxTarget::MoveSpeed
    } else if body.contains("傷害") {
        PerSbMaxTarget::AllDamage
    } else {
        return None;
    };
    let clean = body.trim_start_matches("額外").trim_start();
    let (per_stack_pct, rest) = parse_leading_num_or_range(clean)?;
    if !rest.trim_start().starts_with('%') {
        return None;
    }
    let cap_pct = parse_value_cap(body);
    Some(PerSbMaxRule {
        is_more,
        per_stack_pct,
        target,
        cap_pct,
    })
}

/// 解析「每 +X% 法術迸發充能速度，法術迸發釋放的技能額外 +Y% 擊中傷害，最多額外 +Z%」
pub fn parse_charge_speed_to_hit_more(text: &str) -> Option<(f64, f64, Option<f64>)> {
    let n = normalize_sb_text(text);
    for seg in n.split(|c| c == '；' || c == ';' || c == '\n') {
        let s = seg.trim();
        let Some(p_idx) = s.find("每") else {
            continue;
        };
        if !s.contains("法術迸發充能速度") || !s.contains("擊中傷害") {
            continue;
        }
        let after_per = &s[p_idx + "每".len()..];
        let (step, rest1) = parse_leading_num_or_range(after_per)?;
        if step <= 0.0 || !rest1.trim_start().starts_with('%') {
            continue;
        }
        let hit_pos = s.find("擊中傷害")?;
        let bonus = parse_trailing_pct(&s[..hit_pos])?;
        let cap = parse_value_cap(&s[hit_pos..]);
        return Some((step, bonus, cap));
    }
    None
}

fn normalize_sb_text(s: &str) -> String {
    s.replace("移动", "移動")
        .replace("基础", "基礎")
        .replace("术", "術")
        .replace("发", "發")
        .replace("发", "發")
        .replace("额", "額")
        .replace("伤", "傷")
        .replace("范", "範")
        .replace("围", "圍")
        .replace("恢", "恢")
        .replace("回", "恢")
        .replace("复", "復")
        .replace("击", "擊")
        .replace("层", "層")
        .replace("时", "時")
        .replace("拥", "擁")
        .replace("鱿", "魷")
        .replace("释放", "釋放")
        .replace("施放", "釋放")
        .replace("于", "於")
}
