//! 動態縮放詞條領域模型（`effects/scaling.rs`）
//!
//! 取代 `calculator.rs` 中原本 6 個鬆散 Regex（`PER_ATTR_RE`、`PER_RECENT_SPEND_RE`、
//! `PER_STAT_RE`、`PER_SEAL_RE`、`PER_SKILL_LV_RE`、`PER_CHAR_LV_RE`），並修復 TLIDB 審計抓出的 Bug：
//! 1. **封印單位嚴格分離**：`每封印 100 魔力`（如 `月華斬：月蝕`）為絕對魔力點數，不可誤當成 `%`！
//! 2. **最高／最低屬性支援**：支援 `王事枯榮`（最高屬性）與 `知識之神的悼言`（最低屬性）。
//! 3. **主體與時間窗隔離**：排除 `智械召喚物`／`召喚物` 專屬縮放（如 `量子匯流`）誤套玩家。
//! 4. **技能等級標籤分支完整**：區分法術、攻擊、主動、被動、核心、五元素與全部。
//! 5. 支援 `(a–b)` 滾動步長範圍值與繁簡字體相容。

use super::Subject;
use serde::{Deserialize, Serialize};

/// 封印資源單位（嚴格區分百分比與絕對點數）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SealUnit {
    Percent,
    Flat,
}

/// 封印資源類型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SealResource {
    Life,
    Mana,
}

/// 屬性縮放來源類型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttrSource {
    Str,
    Dex,
    Int,
    AllSum,
    Highest,
    Lowest,
}

/// 角色資源／防禦縮放來源類型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatResource {
    Armor,
    Evasion,
    MaxLife,
    MaxEs,
    MaxMana,
}

/// 技能等級縮放目標標籤
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillLvScope {
    All,
    Active,
    Passive,
    Core,
    Spell,
    Attack,
    Phys,
    Fire,
    Cold,
    Lightning,
    Erosion,
}

/// 結構化動態縮放規則
#[derive(Debug, Clone, PartialEq)]
pub struct ScalingRule {
    pub subject: Subject,
    pub kind: ScalingKind,
    pub effect_text: String,
    pub raw_text: String,
    pub requires_full_mana: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScalingKind {
    PerAttr {
        source: AttrSource,
        step: f64,
    },
    PerRecentSpend {
        resource: SealResource,
        unit: SealUnit,
        step: f64,
        window_secs: f64,
    },
    PerStat {
        resource: StatResource,
        step: f64,
    },
    PerSeal {
        resource: SealResource,
        unit: SealUnit,
        step: f64,
    },
    PerSkillLv {
        scope: SkillLvScope,
        step: f64,
    },
    PerCharLv {
        step: f64,
    },
}

/// 嘗試將單行動態詞條解析為結構化 `ScalingRule`（零 Regex）
pub fn parse_scaling_rule(raw_line: &str) -> Option<ScalingRule> {
    let line = raw_line.trim();
    if line.is_empty() {
        return None;
    }
    let norm = line
        .replace('，', ",")
        .replace("拥有", "擁有")
        .replace("点", "點")
        .replace("属", "屬")
        .replace("护", "護")
        .replace("闪", "閃")
        .replace("术", "術")
        .replace("击", "擊")
        .replace("级", "級")
        .replace("腐蚀", "腐蝕")
        .replace("闪电", "閃電")
        .replace("动", "動");

    // 判斷主體：純召喚物／智械召喚物專屬縮放（如「量子匯流」）必須隔離，絕不套用玩家
    let subject = if (norm.contains("召喚物") || norm.contains("智械召喚物"))
        && !norm.contains("你和召喚物")
        && !norm.contains("你與召喚物")
        && !norm.starts_with("你")
    {
        Subject::Minion
    } else {
        Subject::Player
    };

    let requires_full_mana =
        norm.contains("滿魔時") && !norm.contains("非滿魔");

    // 以逗號切割「條件前段」與「效果後段」
    let (cond_part, effect_part) = split_condition_effect(&norm)?;
    let effect_text = effect_part.trim().to_string();
    if effect_text.is_empty() {
        return None;
    }

    // 1. 「每封印 X(%) (最大)生命/魔力」— 嚴格區分百分比與絕對點數！
    if let Some(pos) = cond_part.find("每封印") {
        let rest = cond_part[pos + "每封印".len()..].trim_start();
        let (step, after_num) = parse_leading_number_or_range(rest)?;
        if step <= 0.0 {
            return None;
        }
        let after_trim = after_num.trim_start();
        let (unit, after_unit) = if let Some(s) = after_trim.strip_prefix('%') {
            (SealUnit::Percent, s.trim_start())
        } else {
            (SealUnit::Flat, after_trim)
        };
        let resource = if after_unit.contains("生命") {
            SealResource::Life
        } else if after_unit.contains("魔力") {
            SealResource::Mana
        } else {
            return None;
        };
        return Some(ScalingRule {
            subject,
            kind: ScalingKind::PerSeal {
                resource,
                unit,
                step,
            },
            effect_text,
            raw_text: line.to_string(),
            requires_full_mana,
        });
    }

    // 2. 「(最近/近期) 每消耗 X(%) (點) 魔力/生命」
    if let Some(pos) = cond_part.find("每消耗") {
        let prefix = &cond_part[..pos];
        let window_secs = if prefix.contains("1 秒") || prefix.contains("1秒") {
            1.0
        } else {
            4.0
        };
        let rest = cond_part[pos + "每消耗".len()..].trim_start();
        let (step, after_num) = parse_leading_number_or_range(rest)?;
        if step <= 0.0 {
            return None;
        }
        let after_trim = after_num.trim_start();
        let (unit, after_unit) = if let Some(s) = after_trim.strip_prefix('%') {
            (SealUnit::Percent, s.trim_start())
        } else {
            (SealUnit::Flat, after_trim)
        };
        let resource = if after_unit.contains("魔力") {
            SealResource::Mana
        } else if after_unit.contains("生命") {
            SealResource::Life
        } else {
            return None;
        };
        return Some(ScalingRule {
            subject,
            kind: ScalingKind::PerRecentSpend {
                resource,
                unit,
                step,
                window_secs,
            },
            effect_text,
            raw_text: line.to_string(),
            requires_full_mana,
        });
    }

    // 找出「每…」起點
    let rest_after_per = find_after_per(&cond_part)?;

    // 3. 「每 +X 級 (標籤)技能等級」
    if rest_after_per.contains("技能等級") {
        let trimmed = rest_after_per.trim_start_matches('+').trim_start();
        let (step, after_num) = parse_leading_number_or_range(trimmed)?;
        if step <= 0.0 {
            return None;
        }
        let scope = parse_skill_lv_scope(after_num);
        return Some(ScalingRule {
            subject,
            kind: ScalingKind::PerSkillLv { scope, step },
            effect_text,
            raw_text: line.to_string(),
            requires_full_mana,
        });
    }

    // 4. 「每 X 點 力量/敏捷/智慧/全屬性/最高/最低屬性」
    if let Some((step, after_num)) = parse_leading_number_or_range(rest_after_per) {
        if step <= 0.0 {
            return None;
        }
        let body = after_num.trim_start().trim_start_matches('點').trim_start();

        // 優先判別最高／最低屬性（王事枯榮、知識之神的悼言）
        if body.contains("最高的屬性") || body.contains("最高屬性") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::Highest,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.contains("最低的屬性") || body.contains("最低屬性") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::Lowest,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body == "力量" || body.starts_with("力量") && !body.contains("、") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::Str,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body == "敏捷" || body.starts_with("敏捷") && !body.contains("、") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::Dex,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body == "智慧" || body.starts_with("智慧") && !body.contains("、") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::Int,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.starts_with("全屬性") || body == "屬性" {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerAttr {
                    source: AttrSource::AllSum,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }

        // 5. 「每 X 點 護甲/閃避/最大生命/最大護盾/最大魔力」
        if body.starts_with("護甲") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerStat {
                    resource: StatResource::Armor,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.starts_with("閃避") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerStat {
                    resource: StatResource::Evasion,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.starts_with("最大護盾") || body.starts_with("護盾") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerStat {
                    resource: StatResource::MaxEs,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.starts_with("最大魔力") || body.starts_with("魔力") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerStat {
                    resource: StatResource::MaxMana,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
        if body.starts_with("最大生命") || body.starts_with("生命") {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerStat {
                    resource: StatResource::MaxLife,
                    step,
                },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }

        // 6. 「每 X 級／等級」角色等級縮放
        let body_no_space = body.trim();
        if body_no_space == "級" || body_no_space == "等級" {
            return Some(ScalingRule {
                subject,
                kind: ScalingKind::PerCharLv { step },
                effect_text,
                raw_text: line.to_string(),
                requires_full_mana,
            });
        }
    }

    None
}

/// 依規則計算 `AttrSource` 對應的屬性值
pub fn resolve_attr_value(source: AttrSource, str_v: f64, dex_v: f64, int_v: f64) -> f64 {
    match source {
        AttrSource::Str => str_v,
        AttrSource::Dex => dex_v,
        AttrSource::Int => int_v,
        AttrSource::AllSum => str_v + dex_v + int_v,
        AttrSource::Highest => str_v.max(dex_v).max(int_v),
        AttrSource::Lowest => str_v.min(dex_v).min(int_v),
    }
}

fn split_condition_effect(norm: &str) -> Option<(&str, &str)> {
    // 優先在「每…」出現後的第一個逗號切割，避免前段「滿魔時，每封印 15% 生命，+1 核心技能等級」誤切
    let per_idx = norm.find('每')?;
    let comma_rel = norm[per_idx..].find(',')?;
    let split_at = per_idx + comma_rel;
    Some((&norm[..split_at], &norm[split_at + 1..]))
}

fn find_after_per(cond_part: &str) -> Option<&str> {
    let idx = cond_part.find('每')?;
    let mut rest = &cond_part[idx + '每'.len_utf8()..];
    for prefix in ["擁有", "有", "次"] {
        if let Some(stripped) = rest.trim_start().strip_prefix(prefix) {
            rest = stripped;
        }
    }
    Some(rest.trim_start())
}

fn parse_skill_lv_scope(after_num: &str) -> SkillLvScope {
    let s = after_num.trim_start().trim_start_matches('級');
    if s.contains("法術") {
        SkillLvScope::Spell
    } else if s.contains("攻擊") {
        SkillLvScope::Attack
    } else if s.contains("核心") {
        SkillLvScope::Core
    } else if s.contains("主動") {
        SkillLvScope::Active
    } else if s.contains("被動") {
        SkillLvScope::Passive
    } else if s.contains("物理") {
        SkillLvScope::Phys
    } else if s.contains("火焰") {
        SkillLvScope::Fire
    } else if s.contains("冰冷") {
        SkillLvScope::Cold
    } else if s.contains("閃電") {
        SkillLvScope::Lightning
    } else if s.contains("腐蝕") {
        SkillLvScope::Erosion
    } else {
        SkillLvScope::All
    }
}

fn parse_leading_number_or_range(s: &str) -> Option<(f64, &str)> {
    let trimmed = s.trim_start();
    if let Some(inner_start) = trimmed.strip_prefix('(') {
        let close = inner_start.find(')')?;
        let inner = &inner_start[..close];
        let rest = &inner_start[close + 1..];
        for sep in ['–', '~', '—', '-'] {
            if let Some(pos) = inner.find(sep) {
                let a = inner[..pos].trim().parse::<f64>().ok()?;
                let b = inner[pos + sep.len_utf8()..].trim().parse::<f64>().ok()?;
                return Some(((a + b) * 0.5, rest));
            }
        }
        let v = inner.trim().parse::<f64>().ok()?;
        return Some((v, rest));
    }
    let mut end = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    let v = trimmed[..end].parse::<f64>().ok()?;
    Some((v, &trimmed[end..]))
}
