//! 編年史異常與控制狀態結構化登錄與詞典對應（無脆弱正則斷句）
//!
//! 設計原則：
//! 1. 不刪除中文空白、不猜逗號斷句；以明確的主詞／條件／狀態詞典（最長優先匹配）
//!    自然處理「免疫冰結免疫減速」「免疫創傷、點燃和凋零」「免疫致盲與虛弱」等黏連句。
//! 2. 嚴格區分主詞（玩家 / 召喚物 / 敵人）與觸發條件，杜絕誤套。
//! 3. 支援全量 TLIDB 覆蓋率守護測試（`classify_status_text`）。

use super::status::{StatusEffect, StatusGroup, StatusKind, StatusScope};
use super::{BlessingKind, Condition, Effect, EffectKind, Subject};

/// 供覆蓋率守護測試與呼叫端使用的分類結果
#[derive(Debug, Clone, PartialEq)]
pub enum StatusMatchOutcome {
    /// 成功解析出至少一筆結構化 `Effect`
    Matched(Vec<Effect>),
    /// 明確識別為「非防禦端／非異常狀態」（如敵方點燃擴散、對點燃敵人增傷、元素傷害免疫等）
    IgnoredNonDefense(&'static str),
    /// 未命中任何異常／控制防禦關鍵字
    NotStatusRelated,
}

/// 由最長至最短排序的狀態／群組詞典（避免「元素異常狀態」被「異常狀態」截斷）
const STATUS_LEXICON: &[(&str, StatusScope)] = &[
    ("元素異常狀態", StatusScope::Group(StatusGroup::ElementalAilments)),
    ("元素異常", StatusScope::Group(StatusGroup::ElementalAilments)),
    ("控制類狀態", StatusScope::Group(StatusGroup::ControlEffects)),
    ("異常狀態", StatusScope::Group(StatusGroup::AllAilments)),
    ("點燃", StatusScope::Single(StatusKind::Ignite)),
    ("冰結", StatusScope::Single(StatusKind::Frostbite)),
    ("冰封", StatusScope::Single(StatusKind::Freeze)),
    ("麻痺", StatusScope::Single(StatusKind::Numbed)),
    ("創傷", StatusScope::Single(StatusKind::Trauma)),
    ("凋零", StatusScope::Single(StatusKind::Wilt)),
    ("減速", StatusScope::Single(StatusKind::Slow)),
    ("致盲", StatusScope::Single(StatusKind::Blind)),
    ("虛弱", StatusScope::Single(StatusKind::Weakness)),
    ("癱瘓", StatusScope::Single(StatusKind::Paralysis)),
    ("詛咒", StatusScope::Single(StatusKind::Curse)),
];

/// 非異常狀態的傷害免疫（例如召喚物免疫火焰／物理／腐蝕傷害）
const NON_STATUS_DMG_IMMUNES: &[&str] = &[
    "火焰傷害",
    "冰冷傷害",
    "閃電傷害",
    "物理傷害",
    "腐蝕傷害",
    "元素傷害",
    "持續傷害",
    "傷害",
];

/// 主入口：將單段或多行文字轉換為結構化異常／控制狀態 `Effect` 清單
pub fn extract_status_effects(raw_block: &str, source_label: &str) -> Vec<Effect> {
    match classify_status_text(raw_block, source_label) {
        StatusMatchOutcome::Matched(list) => list,
        _ => Vec::new(),
    }
}

/// 支援倍率縮放的入口（供神格石板冥王審判／浸染倍率等場景使用）
pub fn extract_status_effects_scaled(
    raw_block: &str,
    source_label: &str,
    scale_factor: f64,
) -> Vec<Effect> {
    let mut list = extract_status_effects(raw_block, source_label);
    if (scale_factor - 1.0).abs() > 1e-6 {
        for eff in &mut list {
            if let EffectKind::Status(se) = &mut eff.kind {
                match se {
                    StatusEffect::AvoidPct { pct, .. }
                    | StatusEffect::EffectIncPct { pct, .. }
                    | StatusEffect::DamageTakenIncPct { pct, .. }
                    | StatusEffect::DamageTakenMorePct { pct, .. } => {
                        *pct = (*pct * scale_factor * 100.0).round() / 100.0;
                    }
                    StatusEffect::Immune { .. } | StatusEffect::DamageImmune { .. } => {}
                }
            }
        }
    }
    list
}

/// 分類單段或多行文字（供引擎與全量 TLIDB 覆蓋率守護測試共用）
pub fn classify_status_text(raw_block: &str, source_label: &str) -> StatusMatchOutcome {
    let mut effects: Vec<Effect> = Vec::new();
    let mut saw_ignored = false;
    let mut saw_status_keyword = false;
    let mut first_ignore_reason: &'static str = "非狀態防禦詞條";

    // 若多行來自雙重宿命（第一行為觸發前提），保留為整段條件上下文
    let has_dual_kismet_header = raw_block.contains("如果契約板上存在兩個該天命");
    // 魔靈之源多行／單行判定
    let is_magus_elem_opt = raw_block.contains("同時受到寒冰之源、火焰之源和雷霆之源影響時");
    let is_magus_dot_opt = raw_block.contains("同時受到磐石之源和腐化之源影響時");

    for raw_seg in raw_block.split(|c| c == '\n' || c == ';' || c == '；' || c == '。') {
        let seg = raw_seg.trim();
        if seg.is_empty() {
            continue;
        }
        // 先行識別特殊固定條目
        if seg.contains("反作用力之虹") || seg.contains("溢出的避免元素異常機率") {
            saw_ignored = true;
            first_ignore_reason = "溢出避免元素異常轉元素抗性（反作用力之虹）";
            continue;
        }
        if seg.contains("如果契約板上存在兩個該天命") {
            saw_ignored = true;
            first_ignore_reason = "雙重宿命前置標題";
            continue;
        }

        // 粗篩：是否含有任何本系統關注的關鍵字
        if !contains_any_tracked_keyword(seg) {
            continue;
        }
        saw_status_keyword = true;

        // 1. 判定 `[抵抗]` 核心天賦（每有 1% 有效腐蝕抗性，+1% 機率避免元素異常狀態）
        if seg.contains("有效腐蝕抗性") && seg.contains("避免元素異常") {
            let pct_per_res = extract_number_after_keyword(seg, "，")
                .or_else(|| extract_last_signed_number_before(seg, "% 機率避免"))
                .unwrap_or(1.0)
                .abs();
            effects.push(Effect {
                subject: Subject::Player,
                condition: Condition::Always,
                kind: EffectKind::CorrosiveResToElemAilmentAvoid { pct_per_res },
                source_label: source_label.to_string(),
                raw_text: seg.to_string(),
            });
            continue;
        }

        // 2. 判定 `元素師的悼言`（可能同時出現在多行或單行）
        if seg.contains("元素師的悼言") && !seg.contains("避免元素異常") {
            saw_ignored = true;
            first_ignore_reason = "元素師悼言基礎減抗（不含避免異常）";
            continue;
        }

        // 3. 決定這一段的預設條件（可被子句內更精確條件覆寫）
        let mut base_cond = if has_dual_kismet_header {
            Condition::DualKismetActive
        } else if is_magus_elem_opt {
            Condition::MagusOriginsActive(&["寒冰之源", "火焰之源", "雷霆之源"])
        } else if is_magus_dot_opt {
            Condition::MagusOriginsActive(&["磐石之源", "腐化之源"])
        } else {
            Condition::Always
        };

        if let Some(detected) = detect_condition(seg) {
            base_cond = detected;
        }

        // 4. 針對「同時有多個主詞子句黏在同一行」的情境做乾淨切分
        //    例如：「+18% 冰冷抗性 召喚物免疫冰冷傷害 召喚物免疫冰結和冰封」
        let sub_clauses = split_subject_markers(seg);
        let mut matched_in_seg = false;

        for clause in sub_clauses {
            let clause = clause.trim();
            if clause.is_empty() || !contains_any_tracked_keyword(clause) {
                continue;
            }
            let cond = detect_condition(clause).unwrap_or_else(|| base_cond.clone());
            let subject = detect_subject(clause);

            // (a) 掃描所有「免疫...」區段（支援「免疫冰結免疫減速」無標點黏連）
            let immunes = scan_immune_effects(clause, subject, &cond, source_label);
            if !immunes.is_empty() {
                effects.extend(immunes);
                matched_in_seg = true;
            }

            // (b) 掃描所有「避免...」區段
            let avoids = scan_avoid_effects(clause, subject, &cond, source_label);
            if !avoids.is_empty() {
                effects.extend(avoids);
                matched_in_seg = true;
            }

            // (c) 掃描所有「受到...效果／傷害」區段
            let takens = scan_taken_effects(clause, subject, &cond, source_label);
            if !takens.is_empty() {
                effects.extend(takens);
                matched_in_seg = true;
            }
        }

        if !matched_in_seg {
            if let Some(reason) = classify_ignored_reason(seg) {
                saw_ignored = true;
                first_ignore_reason = reason;
            }
        }
    }

    if !effects.is_empty() {
        StatusMatchOutcome::Matched(effects)
    } else if saw_ignored {
        StatusMatchOutcome::IgnoredNonDefense(first_ignore_reason)
    } else if saw_status_keyword {
        // 即使某句只出現關鍵字但不屬於狀態防禦（如純傷害免疫或敵方詞條），
        // 也交給呼叫端與測試判斷；此處檢查是否為已知非防禦句
        if let Some(reason) = classify_ignored_reason(raw_block) {
            StatusMatchOutcome::IgnoredNonDefense(reason)
        } else {
            StatusMatchOutcome::NotStatusRelated
        }
    } else {
        StatusMatchOutcome::NotStatusRelated
    }
}

fn contains_any_tracked_keyword(s: &str) -> bool {
    s.contains("免疫")
        || s.contains("避免元素異常")
        || s.contains("避免異常狀態")
        || s.contains("避免控制類狀態")
        || (s.contains("受到") && (s.contains("效果") || s.contains("傷害")))
        || s.contains("有效腐蝕抗性")
        || s.contains("反作用力之虹")
        || s.contains("元素師的悼言")
}

/// 依明確主詞標記（「你和召喚物」「召喚物」）切開黏在同一行的多主詞段落
fn split_subject_markers(seg: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < seg.len() {
        let rest = &seg[i..];
        let is_split = if rest.starts_with("你和召喚物免疫") {
            true
        } else if rest.starts_with("召喚物免疫") && !seg[..i].ends_with("你和") {
            true
        } else {
            false
        };
        if is_split && i > start {
            parts.push(&seg[start..i]);
            start = i;
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        i += ch.len_utf8();
    }
    if start < seg.len() {
        parts.push(&seg[start..]);
    }
    if parts.is_empty() {
        vec![seg]
    } else {
        parts
    }
}

/// 判定單一子句的作用主體
fn detect_subject(clause: &str) -> Subject {
    if clause.contains("你和召喚物") || clause.contains("玩家和召喚物") {
        return Subject::PlayerAndMinion;
    }
    if clause.contains("召喚物免疫") || clause.contains("召喚物受到") {
        return Subject::Minion;
    }
    // 敵人免疫或對敵人施加增傷／效果減益（絕不可誤套至玩家！）
    if clause.contains("敵人免疫")
        || clause.contains("目標免疫")
        || clause.contains("敵人所受到")
        || clause.contains("敵人受到")
        || clause.contains("使敵人額外")
        || clause.contains("使敵人")
        || clause.contains("使目標額外")
        || clause.contains("使目標")
        || (clause.contains("敵人") && clause.contains("且免疫"))
    {
        return Subject::Enemy;
    }
    Subject::Player
}

/// 辨識子句中的條件前綴
fn detect_condition(clause: &str) -> Option<Condition> {
    if clause.contains("至少擁有") && clause.contains("層聚能祝福上限時") {
        let n = extract_first_int_after(clause, "至少擁有").unwrap_or(10);
        return Some(Condition::FocusBlessingCapAtLeast(n));
    }
    if clause.contains("靈動祝福達到上限時") {
        return Some(Condition::MaxBlessing(BlessingKind::Agility));
    }
    if clause.contains("聚能祝福達到上限時") {
        return Some(Condition::MaxBlessing(BlessingKind::Focus));
    }
    if clause.contains("堅韌祝福達到上限時") {
        return Some(Condition::MaxBlessing(BlessingKind::Tenacity));
    }
    if clause.contains("擁有戰意時") {
        return Some(Condition::HasFervor);
    }
    if clause.contains("擁有護盾時") {
        return Some(Condition::HasShield);
    }
    if clause.contains("攻擊和法術格擋率不小於") {
        let pct = extract_first_int_after(clause, "不小於").unwrap_or(50) as f64;
        return Some(Condition::BlockBothAtLeast(pct));
    }
    if clause.contains("至少溢出") && clause.contains("層引導層數下限時") {
        let n = extract_first_int_after(clause, "至少溢出").unwrap_or(1);
        return Some(Condition::ChannellingMinOverflow(n));
    }
    if clause.contains("在神域內時") {
        return Some(Condition::InDivineRealm);
    }
    if clause.contains("範圍內啟動") && clause.contains("個傳奇中型天賦時") {
        let n = extract_first_int_after(clause, "範圍內啟動").unwrap_or(2).max(1) as usize;
        return Some(Condition::PrismLegendaryActiveAtLeast(n));
    }
    if clause.contains("同時受到寒冰之源、火焰之源和雷霆之源影響時") {
        return Some(Condition::MagusOriginsActive(&[
            "寒冰之源",
            "火焰之源",
            "雷霆之源",
        ]));
    }
    if clause.contains("同時受到磐石之源和腐化之源影響時") {
        return Some(Condition::MagusOriginsActive(&["磐石之源", "腐化之源"]));
    }
    if clause.contains("在 4 秒內") || clause.contains("釋放被輔助技能後") {
        return Some(Condition::TemporaryBuff {
            label: "恢復技能釋放後",
            secs: 4.0,
        });
    }
    if clause.contains("每吞噬 1 點迷蹤值") {
        return Some(Condition::Unresolved("每吞噬 1 點迷蹤值（動態迷蹤尚未串接）"));
    }
    None
}

/// 掃描子句內所有「免疫…」區塊，天然支援無分隔黏連（如「免疫冰結免疫減速」）
fn scan_immune_effects(
    clause: &str,
    subject: Subject,
    cond: &Condition,
    source_label: &str,
) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut search_pos = 0;

    while let Some(rel) = clause[search_pos..].find("免疫") {
        let kw_end = search_pos + rel + "免疫".len();
        let mut cursor = kw_end;
        // 讀取「免疫」後面連續的狀態詞（支援頓號、和、與、逗號、空白分隔）
        loop {
            let rest = &clause[cursor..];
            // 跳過列舉連接詞與空白
            let trimmed_rest = rest.trim_start_matches(|c: char| {
                c.is_whitespace() || c == '、' || c == '和' || c == '與' || c == ',' || c == '，'
            });
            let consumed_sep = rest.len() - trimmed_rest.len();
            cursor += consumed_sep;
            let rest = trimmed_rest;

            // 若立刻碰到下一個「免疫」，結束當前這組，讓外層迴圈繼續處理
            if rest.is_empty() || rest.starts_with("免疫") {
                break;
            }
            // 若命中非異常的純傷害免疫，跳過該詞並繼續（避免誤認）
            if let Some(dmg_kw) = NON_STATUS_DMG_IMMUNES.iter().find(|k| rest.starts_with(**k)) {
                cursor += dmg_kw.len();
                break;
            }
            // 最長優先匹配狀態詞典
            if let Some((kw, scope)) = STATUS_LEXICON.iter().find(|(k, _)| rest.starts_with(*k)) {
                let after = &rest[kw.len()..];
                let is_damage_immune = after.starts_with("傷害");
                let status_eff = if is_damage_immune {
                    StatusEffect::DamageImmune { scope: *scope }
                } else {
                    StatusEffect::Immune { scope: *scope }
                };
                out.push(Effect {
                    subject,
                    condition: cond.clone(),
                    kind: EffectKind::Status(status_eff),
                    source_label: source_label.to_string(),
                    raw_text: clause.to_string(),
                });
                cursor += kw.len() + if is_damage_immune { "傷害".len() } else { 0 };
                continue;
            }
            break;
        }
        search_pos = cursor.max(kw_end);
    }
    out
}

/// 掃描子句內所有「避免…」區塊（例如「+(26–30)% 機率避免元素異常狀態」）
fn scan_avoid_effects(
    clause: &str,
    subject: Subject,
    cond: &Condition,
    source_label: &str,
) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut search_pos = 0;

    while let Some(rel) = clause[search_pos..].find("避免") {
        let abs_pos = search_pos + rel;
        let before = &clause[..abs_pos];
        let after = &clause[abs_pos + "避免".len()..];

        // 排除「無法避免傷害」「避免傷害」「避免法術傷害」「避免被格擋的傷害」
        if let Some((kw, scope)) = STATUS_LEXICON.iter().find(|(k, _)| after.starts_with(*k)) {
            if let Some(pct) = extract_last_signed_number_before(before, "%") {
                out.push(Effect {
                    subject,
                    condition: cond.clone(),
                    kind: EffectKind::Status(StatusEffect::AvoidPct { scope: *scope, pct }),
                    source_label: source_label.to_string(),
                    raw_text: clause.to_string(),
                });
            } else if clause.contains("每吞噬 1 點迷蹤值") {
                // 新神·誑語破：動態每點 1.5%
                out.push(Effect {
                    subject,
                    condition: cond.clone(),
                    kind: EffectKind::Status(StatusEffect::AvoidPct { scope: *scope, pct: 0.0 }),
                    source_label: source_label.to_string(),
                    raw_text: clause.to_string(),
                });
            }
            search_pos = abs_pos + "避免".len() + kw.len();
        } else {
            search_pos = abs_pos + "避免".len();
        }
    }
    out
}

/// 掃描子句內所有「受到[的]...效果／傷害」區塊
fn scan_taken_effects(
    clause: &str,
    subject: Subject,
    cond: &Condition,
    source_label: &str,
) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut search_pos = 0;

    while let Some(rel) = clause[search_pos..].find("受到") {
        let abs_pos = search_pos + rel;
        let before = &clause[..abs_pos];
        let mut after = &clause[abs_pos + "受到".len()..];
        if let Some(stripped) = after.strip_prefix("的") {
            after = stripped;
        }
        after = after.trim_start();

        // 連續讀取狀態詞（支援「癱瘓、虛弱、減速效果」）
        let mut scopes: Vec<StatusScope> = Vec::new();
        let mut cursor_str = after;
        loop {
            let trimmed = cursor_str.trim_start_matches(|c: char| {
                c.is_whitespace() || c == '、' || c == '和' || c == '與' || c == ',' || c == '，'
            });
            if let Some((kw, scope)) = STATUS_LEXICON.iter().find(|(k, _)| trimmed.starts_with(*k))
            {
                scopes.push(*scope);
                cursor_str = &trimmed[kw.len()..];
                continue;
            }
            cursor_str = trimmed;
            break;
        }

        if !scopes.is_empty() {
            let is_effect = cursor_str.starts_with("效果");
            let is_damage = cursor_str.starts_with("傷害");
            if is_effect || is_damage {
                if let Some(pct) = extract_last_signed_number_before(before, "%") {
                    let is_more = has_recent_extra_keyword(before);
                    for scope in scopes {
                        let se = if is_effect {
                            StatusEffect::EffectIncPct { scope, pct }
                        } else if is_more {
                            StatusEffect::DamageTakenMorePct { scope, pct }
                        } else {
                            StatusEffect::DamageTakenIncPct { scope, pct }
                        };
                        out.push(Effect {
                            subject,
                            condition: cond.clone(),
                            kind: EffectKind::Status(se),
                            source_label: source_label.to_string(),
                            raw_text: clause.to_string(),
                        });
                    }
                }
            }
        }
        search_pos = abs_pos + "受到".len();
    }
    out
}

fn classify_ignored_reason(s: &str) -> Option<&'static str> {
    if s.contains("免疫火焰傷害")
        || s.contains("免疫冰冷傷害")
        || s.contains("免疫閃電傷害")
        || s.contains("免疫物理傷害")
        || s.contains("免疫腐蝕傷害")
        || s.contains("免疫傷害")
    {
        return Some("非異常狀態之純傷害免疫");
    }
    if s.contains("無法避免傷害") || s.contains("避免法術傷害") || s.contains("避免被格擋的傷害") {
        return Some("一般傷害避免（非異常狀態）");
    }
    if s.contains("反作用力之虹") || s.contains("溢出的避免元素異常機率") {
        return Some("溢出避免元素異常轉元素抗性");
    }
    if s.contains("你一直受到") && s.contains("點傷害的點燃") {
        return Some("龍息護甲固定點傷自點燃觸發");
    }
    if s.contains("元素師的悼言") && !s.contains("避免元素異常") {
        return Some("元素師悼言基礎減抗");
    }
    if s.contains("如果契約板上存在兩個該天命") {
        return Some("雙重宿命前置標題");
    }
    if s.contains("{v}") {
        return Some("數值格式化模板字串");
    }
    if s.contains("敵人每受到") || s.contains("受到地面持續傷害的敵人") {
        return Some("敵方狀態判定");
    }
    None
}

/// 判斷 `before`（緊鄰 `受到` 之前）的數值修飾前綴是否包含「額外」
fn has_recent_extra_keyword(before: &str) -> bool {
    let tail_chars: Vec<char> = before.chars().rev().take(18).collect();
    let tail: String = tail_chars.into_iter().rev().collect();
    tail.contains("額外") || tail.contains("额外")
}

/// 從 `before` 中找到最後一個 `marker`（如 `%`）之前的數字；支援 `+30`、`-95` 與 `(26–30)`、`(-50–-30)`（取最大值／右端）
fn extract_last_signed_number_before(before: &str, marker: &str) -> Option<f64> {
    let idx = before.rfind(marker)?;
    let mut s = before[..idx].trim_end();
    if let Some(stripped) = s.strip_suffix(')') {
        s = stripped.trim_end();
    } else if let Some(stripped) = s.strip_suffix('）') {
        s = stripped.trim_end();
    }
    // 反向抓取數字與小數點
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1].is_ascii_whitespace()) {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        start -= 1;
    }
    if start == end {
        return None;
    }
    // 若前方緊鄰 `-`（或負號），納入正負號
    if start > 0 && (bytes[start - 1] == b'-' || bytes[start - 1] == b'+') {
        start -= 1;
    }
    let token = &s[start..end];
    token.parse::<f64>().ok()
}

fn extract_first_int_after(s: &str, keyword: &str) -> Option<i32> {
    let start = s.find(keyword)? + keyword.len();
    let rest = &s[start..];
    // 支援 `(3–4)` 取右端最大值
    if let Some(lp) = rest.find(|c| c == '(' || c == '（') {
        let between = &rest[..lp];
        if !between.chars().any(|c| c.is_ascii_digit()) {
            let inside = &rest[lp..];
            if let Some(rp) = inside.find(|c| c == ')' || c == '）') {
                let inner = &inside[..rp];
                if let Some(last) = inner
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|p| !p.is_empty())
                    .last()
                {
                    if let Ok(v) = last.parse::<i32>() {
                        return Some(v);
                    }
                }
            }
        }
    }
    let mut num = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
        } else if !num.is_empty() {
            break;
        }
    }
    num.parse::<i32>().ok()
}

fn extract_number_after_keyword(s: &str, keyword: &str) -> Option<f64> {
    let start = s.find(keyword)? + keyword.len();
    let rest = &s[start..];
    let mut num = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            num.push(ch);
        } else if !num.is_empty() {
            break;
        }
    }
    num.parse::<f64>().ok()
}
