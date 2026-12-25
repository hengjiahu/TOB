//! 全來源統一條件中心（`effects/conditions.rs`）
//!
//! 取代原本分散在 `ocr.rs`、`calculator.rs` 與 `app.rs` 的三套條件邏輯：
//! 1. 使用穩定的 FNV-1a `ConditionKey`（`"cond_<16hex>"`），徹底根除 `auto_cond_{len}` 撞號
//!    與刪除舊項後衝突的問題。
//! 2. 掃描全來源（裝備、神格石板、天賦／稜鏡、追憶、契約／雙生天命），並明確排除已由
//!    `BlessingSystem` 與 `StatusDefenseSystem` 權威接管的詞條，避免重複計算。
//! 3. 統一管理右側「條件」分頁的情境手動開關（`SituationalToggles`）。

use crate::models::{BuildContext, GearSlot};
use crate::ocr::is_conditional_affix_line;
use serde::{Deserialize, Serialize};

/// 條件頁統一管理的情境手動開關（預設皆關閉，不憑空常駐）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SituationalToggles {
    /// 是否處於神域內（影響 `[邁過神域之檻]`）
    pub in_divine_realm: bool,
    /// 引導層數下限溢出層數（影響 `冥河之下` 等）
    pub channelling_min_overflow: i32,
    /// 是否同時受寒冰之源、火焰之源與雷霆之源影響
    pub magus_elem_origins_active: bool,
    /// 是否同時受磐石之源與腐化之源影響
    pub magus_dot_origins_active: bool,
    /// 是否處於恢復技能釋放後 4 秒臨時效果（如 `精密 調合`／`精密 淨化`）
    pub temporary_recovery_buff_active: bool,
    /// `炙手可熱`：最近施放核心法術技能層數（0..=10，預設 0 保守）
    pub scorching_hot_stacks: i32,
    /// `刀鋒行者`：如果最近消耗過靈動祝福（+100% 攻擊激進效果，預設 false 保守）
    pub recent_consumed_agility_blessing: bool,
    /// 擊敗時 25% 機率獲得攻擊激進（預設 false 保守）
    pub on_kill_attack_aggression: bool,
    /// `三思而行`：擁有迅捷時最近每移動 3 米層數（0..=3，預設 0 保守）
    pub think_thrice_stacks: i32,
    /// `酷貓宅急便`：貓用興奮劑層數達上限時擁有攻擊激進（預設 false 保守）
    pub cat_stimulant_at_cap: bool,
    /// `雙生天命：怨偶`：目前啟動糾纏數量（0..=6，預設 0 保守）
    pub active_entanglement_count: i32,
}

/// 自動偵測出的單筆條件式詞條（具穩定識別碼 `key`）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedCondition {
    pub key: String,
    pub source_label: String,
    pub label: String,
    pub raw_text: String,
}

/// 計算穩定的條件識別碼（FNV-1a 64-bit，格式：`cond_<16hex>`）
pub fn stable_condition_key(source_label: &str, raw_text: &str) -> String {
    const FNV_OFFSET: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;
    let mut hash = FNV_OFFSET;
    for b in source_label.trim().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0u8 as u64;
    hash = hash.wrapping_mul(FNV_PRIME);
    for b in raw_text.trim().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("cond_{:016x}", hash)
}

/// 是否屬已由 `BlessingSystem` 或 `StatusDefenseSystem` 權威接管的條件詞條（禁止再重複塞進通用條件清單雙算）
pub fn is_handled_by_domain_system(t: &str) -> bool {
    // 祝福門檻／滿層由 `BlessingSystem` 接管
    if (t.contains("至少擁有") || t.contains("至少拥有"))
        && (t.contains("聚能祝福") || t.contains("靈動祝福") || t.contains("堅韌祝福"))
    {
        return true;
    }
    if t.contains("祝福達到上限時") || t.contains("祝福达到上限时") {
        return true;
    }
    // 單純「擁有戰意時，免疫…」由 `StatusDefenseSystem` 接管
    if t.contains("擁有戰意時") && t.contains("免疫") && !t.contains("傷害") {
        return true;
    }
    // 單純「擁有護盾時，免疫…」由 `StatusDefenseSystem` 接管
    if t.contains("擁有護盾時") && t.contains("免疫") && !t.contains("傷害") {
        return true;
    }
    false
}

pub fn should_expose_as_condition(t: &str) -> bool {
    let trimmed = t.trim();
    if trimmed.is_empty() || is_handled_by_domain_system(trimmed) {
        return false;
    }
    if is_conditional_affix_line(trimmed) {
        return true;
    }
    (trimmed.contains('時') || trimmed.contains("最近"))
        && (super::parse_helpers::parse_target_res_reduction(trimmed).is_some()
            || (trimmed.contains("敵人") && trimmed.contains("受到的傷害"))
            || (trimmed.contains("目標") && trimmed.contains("受到的傷害")))
}

fn push_unique(out: &mut Vec<DetectedCondition>, source_label: &str, raw_text: &str) {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return;
    }
    let key = stable_condition_key(source_label, trimmed);
    if out.iter().any(|d| d.key == key || d.raw_text == trimmed) {
        return;
    }
    let preview: String = trimmed.chars().take(20).collect();
    out.push(DetectedCondition {
        key,
        source_label: source_label.to_string(),
        label: format!("[{}] {}", source_label, preview),
        raw_text: trimmed.to_string(),
    });
}

/// 統一掃描全來源的條件式詞條（裝備／神格石板／天賦／追憶／契約雙生天命）
pub fn discover_all_conditions(ctx: &BuildContext) -> Vec<DetectedCondition> {
    let mut found = Vec::new();
    let offhand_locked = ctx.is_offhand_locked();

    // 1. 裝備
    for (slot, item) in &ctx.equipped {
        if *slot == GearSlot::WeaponOff && offhand_locked {
            continue;
        }
        let src = slot.label_zh();
        for affix in &item.affixes {
            for line in affix.raw_text.lines() {
                if should_expose_as_condition(line) {
                    push_unique(&mut found, src, line);
                }
            }
        }
    }

    // 2. 神格石板（已生效條目）
    let board_eval = crate::slates::evaluate_slate_board(&ctx.slate_board);
    for entry in &board_eval.active_entries {
        let disp_clean = entry
            .display_text
            .split(" [")
            .next()
            .unwrap_or(&entry.display_text);
        let src = format!("石板:{}", entry.source_label);
        for line in disp_clean.lines() {
            if should_expose_as_condition(line) {
                push_unique(&mut found, &src, line);
            }
        }
    }

    // 3. 天賦／核心天賦／稜鏡／逆像
    let talent_eval = crate::talents::evaluate_talent_board(&ctx.talent_board);
    for (src_label, raw_text) in &talent_eval.entries {
        for line in raw_text.lines() {
            if should_expose_as_condition(line) {
                push_unique(&mut found, src_label, line);
            }
        }
    }

    // 4. 已解鎖英雄追憶
    for (idx, mem) in ctx.hero.memories.iter().enumerate() {
        if !ctx.hero.is_trait_tier_unlocked(idx) {
            continue;
        }
        for line in mem.raw_text.lines() {
            if should_expose_as_condition(line) {
                push_unique(&mut found, &mem.slot_label, line);
            }
        }
    }

    // 5. 契約板已成對啟動的「雙生天命」條件式效果
    let pact_eval = crate::pacts::evaluate_pact_board(&ctx.pact_board);
    for eff in &pact_eval.effects {
        if !eff.active {
            continue;
        }
        let cond_pair: Option<(&str, &str)> = if eff.title.contains("山洪") {
            Some((
                "[雙生天命:山洪] 滿層法術迸發 (額外 +40% 攻施速)",
                "額外 +40% 攻擊和施法速度",
            ))
        } else if eff.title.contains("女巫之釜") {
            Some((
                "[雙生天命:女巫之釜] 滿盾觸發後 4 秒",
                "額外 +20% 最大魔力\n額外 +10% 法術傷害",
            ))
        } else if eff.title.contains("倒吊鳥") {
            Some(("[雙生天命:倒吊鳥] 至少 3 層偏斜 (傷害幸運)", "傷害幸運"))
        } else if eff.title.contains("指針") {
            Some(("[雙生天命:指針] 滿層偏斜估算 (5 層 +40% 閃避)", "+40% 閃避值"))
        } else if eff.title.contains("石中火") {
            Some(("[雙生天命:石中火] 擁有堅固 (+100% 火抗)", "+100% 火焰抗性"))
        } else if eff.title.contains("破殼") {
            Some(("[雙生天命:破殼] 沒有護盾時 (+30% 封印補償)", "+30% 魔力封印補償"))
        } else if eff.title.contains("絕影") {
            Some(("[雙生天命:絕影] 閃避後 (+30% 移速)", "+30% 移動速度"))
        } else if eff.title.contains("破空之箭") {
            Some((
                "[雙生天命:破空之箭] 位移後 5 秒 (投射物加成)",
                "+20% 投射物速度\n額外 +15% 投射物傷害",
            ))
        } else if eff.title.contains("萬鈞之箭") {
            Some(("[雙生天命:萬鈞之箭] 周圍敵人 (額外 +25% 傷)", "額外 +25% 投射物傷害"))
        } else if eff.title.contains("報喪女妖") {
            Some(("[雙生天命:報喪女妖] 觸發惡兆後 2 秒", "額外 +15% 收割時間"))
        } else if eff.title.contains("蟻後") {
            Some(("[雙生天命:蟻後] 滿 3 層終極技 (疊乘 +9.27%)", "額外 +9.27% 召喚物傷害"))
        } else {
            None
        };
        if let Some((label, raw_text)) = cond_pair {
            let key = stable_condition_key(label, raw_text);
            if !found.iter().any(|d| d.key == key || d.label == label) {
                found.push(DetectedCondition {
                    key,
                    source_label: "雙生天命".to_string(),
                    label: label.to_string(),
                    raw_text: raw_text.to_string(),
                });
            }
        }
    }

    found
}
