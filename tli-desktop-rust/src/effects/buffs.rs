//! 攻擊激進／法術激進／迅捷領域模型（`effects/buffs.rs`）
//!
//! 取代 `calculator.rs` 中原本散落的 `ATK_AGG_EFF_RE`、`SPL_AGG_EFF_RE` 與鬆散字串判斷：
//! - 嚴格區分主體（排除 `召喚物` 專屬詞條，保留「你和召喚物」／「你和友軍」）。
//! - 嚴格區分常駐 vs 條件／疊層（預設保守，由明確狀態或條件頁 `SituationalToggles` 控制）。
//! - 支援 TLIDB 真實變體：黏連句（`擁有迅捷擁有迅捷時`）、併列效果（`攻擊激進和法術激進效果`）、
//!   前綴（`你施加的法術激進效果`）、範圍值（`+(85–100)%`）、`炙手可熱` 動態疊層、
//!   `遊俠的悼言` 戰意閘門、`三思而行` 層數、與天賦稜鏡範圍內傳奇中型天賦數量閘門。

use super::parse_helpers::{normalize_zh_tw, split_range_dash};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// 增益狀態類型（官方 TLIDB 數值）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuffKind {
    /// 攻擊激進：額外 +5% 攻擊速度、額外 +5% 攻擊傷害、+10% 移動速度
    AttackAggression,
    /// 法術激進：額外 +7% 施法速度、額外 +7% 法術傷害、+7% 位移技能冷卻恢復速度
    SpellAggression,
    /// 迅捷：額外 +8% 攻擊、施法、移動速度與位移技能冷卻恢復時間
    Quickness,
}

impl BuffKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            BuffKind::AttackAggression => "攻擊激進",
            BuffKind::SpellAggression => "法術激進",
            BuffKind::Quickness => "迅捷",
        }
    }
}

/// 單一增益的評估快照
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BuffState {
    pub kind: Option<BuffKind>,
    pub has_source: bool,
    pub active: bool,
    pub effect_pct: f64,
    pub source_notes: Vec<String>,
    pub pending_conditional_notes: Vec<String>,
}

impl BuffState {
    pub fn new(kind: BuffKind) -> Self {
        Self {
            kind: Some(kind),
            ..Self::default()
        }
    }

    pub fn effect_mult(&self) -> f64 {
        (1.0 + self.effect_pct / 100.0).max(0.0)
    }

    fn mark_active(&mut self, note: impl Into<String>) {
        self.has_source = true;
        self.active = true;
        let s = note.into();
        if !self.source_notes.contains(&s) {
            self.source_notes.push(s);
        }
    }

    fn mark_pending(&mut self, note: impl Into<String>) {
        self.has_source = true;
        let s = note.into();
        if !self.pending_conditional_notes.contains(&s) {
            self.pending_conditional_notes.push(s);
        }
    }
}

/// 評估激進與迅捷所需的外部權威狀態
#[derive(Debug, Clone, Default)]
pub struct BuffsEvalInput {
    pub is_spell: bool,
    pub fervor_active: bool,
    pub agility_active: bool,
    pub agility_at_cap: bool,
    pub prism_legendary_active_max: usize,
    pub ranger_dirge_aggression_active: bool,
    /// `炙手可熱`（0..=10，預設 0 保守）
    pub scorching_hot_stacks: i32,
    /// `如果最近消耗過靈動祝福，+100% 攻擊激進效果`（預設 false 保守）
    pub recent_consumed_agility_blessing: bool,
    /// `擊敗時，有 25% 機率獲得攻擊激進`（預設 false 保守）
    pub on_kill_attack_aggression: bool,
    /// `三思而行` 最近移動層數（0..=3，預設 0 保守）
    pub think_thrice_stacks: i32,
    /// `酷貓宅急便`：貓用興奮劑層數達上限時擁有攻擊激進（預設 false 保守）
    pub cat_stimulant_at_cap: bool,
    /// `雙生天命：怨偶`：目前啟動糾纏數量（0..=6，預設 0 保守）
    pub active_entanglement_count: i32,
}

/// 攻擊激進／法術激進／迅捷領域系統
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AggressionQuicknessSystem {
    pub attack_aggression: BuffState,
    pub spell_aggression: BuffState,
    pub quickness: BuffState,
    pub has_think_thrice: bool,
    pub think_thrice_active_stacks: i32,
}

impl AggressionQuicknessSystem {
    pub fn evaluate(texts: &[String], input: &BuffsEvalInput) -> Self {
        let mut sys = Self {
            attack_aggression: BuffState::new(BuffKind::AttackAggression),
            spell_aggression: BuffState::new(BuffKind::SpellAggression),
            quickness: BuffState::new(BuffKind::Quickness),
            has_think_thrice: false,
            think_thrice_active_stacks: 0,
        };

        // 遊俠的悼言（戰意閘門已在 Phase C1 前置確認）
        if input.ranger_dirge_aggression_active {
            sys.attack_aggression
                .mark_active("遊俠的悼言（擁有戰意）");
            sys.spell_aggression
                .mark_active("遊俠的悼言（擁有戰意）");
            sys.attack_aggression.effect_pct += 200.0;
            sys.spell_aggression.effect_pct += 200.0;
        }

        let mut has_scorching_hot_rule = false;
        let mut has_agility_consumed_rule = false;
        let mut has_on_kill_atk_agg_rule = false;

        for block in texts {
            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let seg_norm = normalize_buff_text(seg);
                let is_minion_only = is_minion_only_clause(&seg_norm);

                // --- 0. 特殊前置條件規則 ---
                if seg_norm.contains("炙手可熱")
                    || (seg_norm.contains("核心法術技能")
                        && seg_norm.contains("法術激進效果")
                        && seg_norm.contains("最多"))
                {
                    has_scorching_hot_rule = true;
                    sys.spell_aggression.mark_active("炙手可熱");
                    continue;
                }
                if seg_norm.contains("三思而行")
                    || (seg_norm.contains("擁有迅捷時") && seg_norm.contains("最近每移動"))
                {
                    sys.has_think_thrice = true;
                    if seg_norm.contains("擁有迅捷")
                        && !seg_norm.replace("擁有迅捷時", "").trim().is_empty()
                        && seg_norm.starts_with("【")
                    {
                        sys.quickness.mark_active("三思而行");
                    }
                    // 若整段僅為「擁有迅捷 擁有迅捷時，最近每移動...」也要辨識來源
                    if has_standalone_grant(&seg_norm, "迅捷") && !is_minion_only {
                        sys.quickness.mark_active("三思而行");
                    }
                    continue;
                }
                if seg_norm.contains("最近消耗過靈動祝福")
                    && seg_norm.contains("攻擊激進效果")
                {
                    has_agility_consumed_rule = true;
                    if seg_norm.contains("擊中時，獲得攻擊激進")
                        || seg_norm.contains("擊中時,獲得攻擊激進")
                    {
                        sys.attack_aggression.mark_active("擊中獲得攻擊激進");
                    }
                    continue;
                }
                if seg_norm.contains("擊敗時")
                    && seg_norm.contains("機率獲得攻擊激進")
                    && !is_minion_only
                {
                    has_on_kill_atk_agg_rule = true;
                    continue;
                }
                if seg_norm.contains("貓用興奮劑") && seg_norm.contains("攻擊激進") {
                    if input.cat_stimulant_at_cap {
                        sys.attack_aggression
                            .mark_active("貓用興奮劑層數達上限");
                    } else {
                        sys.attack_aggression
                            .mark_pending("貓用興奮劑層數達上限時（可於條件頁開啟）");
                    }
                    continue;
                }
                if seg_norm.contains("每有一個啟動糾纏") && seg_norm.contains("法術激進效果")
                {
                    let cnt = input.active_entanglement_count.clamp(0, 6);
                    if cnt > 0 {
                        let bonus = (cnt as f64) * 25.0;
                        sys.spell_aggression.effect_pct += bonus;
                        sys.spell_aggression.source_notes.push(format!(
                            "啟動糾纏 {} 個 (+{}% 法術激進效果)",
                            cnt,
                            cnt * 25
                        ));
                    } else {
                        sys.spell_aggression
                            .mark_pending("每有一個啟動糾纏 +25% 法術激進效果（目前 0 個，可於條件頁調整）");
                    }
                    continue;
                }
                if seg_norm.contains("遊俠的悼言")
                    || (seg_norm.contains("擁有戰意時獲得攻擊激進")
                        && seg_norm.contains("法術激進"))
                {
                    // 已由 input.ranger_dirge_aggression_active 權威接管，避免重複 +200%
                    if !input.ranger_dirge_aggression_active {
                        sys.attack_aggression
                            .mark_pending("遊俠的悼言：需擁有戰意才生效");
                        sys.spell_aggression
                            .mark_pending("遊俠的悼言：需擁有戰意才生效");
                    }
                    continue;
                }
                if seg_norm.contains("魯莽激進") || seg_norm.contains("逐風飛彈") {
                    // 輔助技能本身屬於條件消費端，非來源
                    continue;
                }

                // 稜鏡範圍內啟動 2 個傳奇中型天賦時
                if let Some(req) = parse_prism_legendary_req(&seg_norm) {
                    if input.prism_legendary_active_max >= req {
                        if seg_norm.contains("獲得攻擊激進")
                            || seg_norm.contains("擁有攻擊激進")
                        {
                            sys.attack_aggression
                                .mark_active(format!("稜鏡啟動≥{}傳奇中型天賦", req));
                        }
                        if seg_norm.contains("獲得法術激進")
                            || seg_norm.contains("擁有法術激進")
                        {
                            sys.spell_aggression
                                .mark_active(format!("稜鏡啟動≥{}傳奇中型天賦", req));
                        }
                    } else {
                        if seg_norm.contains("攻擊激進") {
                            sys.attack_aggression.mark_pending(format!(
                                "需稜鏡範圍啟動 {} 個傳奇中型天賦（目前 {}）",
                                req, input.prism_legendary_active_max
                            ));
                        }
                        if seg_norm.contains("法術激進") {
                            sys.spell_aggression.mark_pending(format!(
                                "需稜鏡範圍啟動 {} 個傳奇中型天賦（目前 {}）",
                                req, input.prism_legendary_active_max
                            ));
                        }
                    }
                    continue;
                }

                // 靈動祝福門檻型迅捷（詭行步／隨機詞）
                if seg_norm.contains("靈動祝福達到上限時") && seg_norm.contains("迅捷") {
                    if input.agility_at_cap {
                        sys.quickness.mark_active("靈動祝福達到上限時");
                    } else {
                        sys.quickness
                            .mark_pending("需靈動祝福達到上限才擁有迅捷");
                    }
                    continue;
                }
                if seg_norm.contains("擁有靈動祝福時") && seg_norm.contains("迅捷") {
                    if input.agility_active {
                        sys.quickness.mark_active("擁有靈動祝福時");
                    } else {
                        sys.quickness.mark_pending("需擁有靈動祝福才擁有迅捷");
                    }
                    continue;
                }

                // 嚴格隔離召喚物專屬詞條（例如「召喚物暴擊時，獲得迅捷」）
                if is_minion_only {
                    continue;
                }

                // --- 1. 偵測增益來源 ---
                // 注意處理黏連句：例如「擁有迅捷擁有迅捷時，...」與「施放攻擊技能時，獲得攻擊激進+(85–100)% 攻擊激進效果」
                if has_standalone_grant(&seg_norm, "攻擊激進") {
                    if seg_norm.contains("施放攻擊技能時") && input.is_spell {
                        sys.attack_aggression
                            .mark_pending("需施放攻擊技能時觸發（當前主技能為法術）");
                    } else if seg_norm.contains("機率獲得攻擊激進") {
                        sys.attack_aggression.mark_pending(seg_norm.clone());
                    } else {
                        sys.attack_aggression.mark_active(short_note(&seg_norm));
                    }
                }
                if has_standalone_grant(&seg_norm, "法術激進") {
                    if seg_norm.contains("施放法術技能時") && !input.is_spell {
                        sys.spell_aggression
                            .mark_pending("需施放法術技能時觸發（當前主技能為攻擊）");
                    } else if seg_norm.contains("機率獲得法術激進") {
                        sys.spell_aggression.mark_pending(seg_norm.clone());
                    } else {
                        sys.spell_aggression.mark_active(short_note(&seg_norm));
                    }
                }
                if has_standalone_grant(&seg_norm, "迅捷") {
                    sys.quickness.mark_active(short_note(&seg_norm));
                }

                // --- 2. 掃描效果百分比（支援併列、你施加的、範圍數值） ---
                let (atk_eff, spl_eff, qck_eff) = scan_buff_effect_pcts(&seg_norm);
                sys.attack_aggression.effect_pct += atk_eff;
                sys.spell_aggression.effect_pct += spl_eff;
                sys.quickness.effect_pct += qck_eff;
            }
        }

        // 套用條件／疊層開關（預設保守 0 / false）
        if has_scorching_hot_rule {
            let st = input.scorching_hot_stacks.clamp(0, 10);
            if st > 0 {
                sys.spell_aggression.effect_pct += (st as f64) * 10.0;
                sys.spell_aggression
                    .source_notes
                    .push(format!("炙手可熱 {} 層 (+{}% 效果)", st, st * 10));
            } else {
                sys.spell_aggression
                    .mark_pending("炙手可熱：0/10 層（可於條件頁調整）");
            }
        }
        if has_agility_consumed_rule {
            if input.recent_consumed_agility_blessing {
                sys.attack_aggression.effect_pct += 100.0;
                sys.attack_aggression
                    .source_notes
                    .push("最近消耗過靈動祝福 (+100% 效果)".to_string());
            } else {
                sys.attack_aggression
                    .mark_pending("需最近消耗過靈動祝福（可於條件頁開啟）");
            }
        }
        if has_on_kill_atk_agg_rule {
            if input.on_kill_attack_aggression {
                sys.attack_aggression
                    .mark_active("擊敗時 25% 機率觸發（條件頁已開啟）");
            } else {
                sys.attack_aggression
                    .mark_pending("擊敗時 25% 機率獲得（可於條件頁開啟）");
            }
        }
        if sys.has_think_thrice && sys.quickness.active {
            sys.think_thrice_active_stacks = input.think_thrice_stacks.clamp(0, 3);
        }

        sys
    }

    /// 官方 TLIDB（Attack_Aggression）：額外 +5% 攻擊速度與攻擊傷害 × 效果倍率
    pub fn attack_aggression_more_pct(&self) -> f64 {
        if self.attack_aggression.active {
            5.0 * self.attack_aggression.effect_mult()
        } else {
            0.0
        }
    }

    /// 官方 TLIDB（Attack_Aggression）：+10% 移動速度 × 效果倍率
    pub fn attack_aggression_move_speed_inc_pct(&self) -> f64 {
        if self.attack_aggression.active {
            10.0 * self.attack_aggression.effect_mult()
        } else {
            0.0
        }
    }

    /// 官方 TLIDB（Spell_Aggression）：額外 +7% 施法速度與法術傷害 × 效果倍率
    pub fn spell_aggression_more_pct(&self) -> f64 {
        if self.spell_aggression.active {
            7.0 * self.spell_aggression.effect_mult()
        } else {
            0.0
        }
    }

    /// 官方 TLIDB（Spell_Aggression）：+7% 位移技能冷卻恢復速度 × 效果倍率
    pub fn spell_aggression_cd_inc_pct(&self) -> f64 {
        if self.spell_aggression.active {
            7.0 * self.spell_aggression.effect_mult()
        } else {
            0.0
        }
    }

    /// 官方 TLIDB（Quickness）：額外 +8% 攻/施/移速與位移技能冷卻恢復時間 × 效果倍率
    pub fn quickness_more_pct(&self) -> f64 {
        if self.quickness.active {
            8.0 * self.quickness.effect_mult()
        } else {
            0.0
        }
    }

    /// `三思而行`：擁有迅捷時，每層 +7% 攻擊與施法速度（0..=3 層）
    pub fn think_thrice_speed_inc_pct(&self) -> f64 {
        if self.has_think_thrice && self.quickness.active {
            (self.think_thrice_active_stacks.clamp(0, 3) as f64) * 7.0
        } else {
            0.0
        }
    }
}

fn normalize_buff_text(s: &str) -> Cow<'_, str> {
    normalize_zh_tw(s)
}

/// 判斷是否純屬「召喚物」專屬子句（排除「你和召喚物」與黏連複合句如 `施放攻擊技能時，獲得攻擊激進召喚物攻擊暴擊時，獲得攻擊激進`）
fn is_minion_only_clause(s: &str) -> bool {
    if !s.contains("召喚物") {
        return false;
    }
    if s.contains("你和召喚物") || s.contains("你與召喚物") || s.contains("你或召喚物") {
        return false;
    }
    // 黏連詞條如「擁有迅捷召喚物擁有迅捷」或「施放攻擊技能時，獲得攻擊激進召喚物…」
    if let Some(pos) = s.find("召喚物") {
        let prefix = s[..pos].trim();
        if !prefix.is_empty()
            && (prefix.contains("擁有") || prefix.contains("獲得") || prefix.contains("你"))
        {
            return false;
        }
    }
    true
}

/// 若句子包含黏連（例如 `擁有迅捷召喚物擁有迅捷` 或 `擁有迅捷擁有迅捷時`），剝離條件查詢 `擁有X時` 與召喚物後半段後判斷是否授予玩家
fn has_standalone_grant(s: &str, name: &str) -> bool {
    let player_part = if let Some(pos) = s.find("召喚物") {
        let prefix = s[..pos].trim();
        if prefix.contains("你和") || prefix.contains("你與") || prefix.contains("你或") {
            s
        } else if !prefix.is_empty() {
            prefix
        } else {
            return false;
        }
    } else {
        s
    };

    let cond_pat = format!("擁有{}時", name);
    let stripped = player_part.replace(&cond_pat, "");
    let own_pat = format!("擁有{}", name);
    let own_sp_pat = format!("擁有 {}", name);
    let gain_pat = format!("獲得{}", name);
    let gain_sp_pat = format!("獲得 {}", name);
    stripped.contains(&own_pat)
        || stripped.contains(&own_sp_pat)
        || stripped.contains(&gain_pat)
        || stripped.contains(&gain_sp_pat)
}

fn parse_prism_legendary_req(s: &str) -> Option<usize> {
    let marker = "範圍內啟動";
    let idx = s.find(marker)?;
    let rest = s[idx + marker.len()..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest.contains("傳奇中型天賦") {
        return None;
    }
    digits.parse::<usize>().ok()
}

/// 掃描 `(攻擊激進效果, 法術激進效果, 迅捷效果)` 百分比（支援併列、`你施加的`、`(85–100)%` 範圍值）
fn scan_buff_effect_pcts(s: &str) -> (f64, f64, f64) {
    let mut atk = 0.0;
    let mut spl = 0.0;
    let mut qck = 0.0;

    // 先處理併列：「攻擊激進和法術激進效果」
    if let Some(pos) = s.find("攻擊激進和法術激進效果") {
        if let Some(v) = parse_pct_before(&s[..pos]) {
            atk += v;
            spl += v;
        }
    } else {
        for (pos, _) in s.match_indices("攻擊激進效果") {
            if let Some(v) = parse_pct_before(&s[..pos]) {
                atk += v;
            }
        }
        for (pos, _) in s.match_indices("法術激進效果") {
            if let Some(v) = parse_pct_before(&s[..pos]) {
                spl += v;
            }
        }
    }
    for (pos, _) in s.match_indices("迅捷效果") {
        if let Some(v) = parse_pct_before(&s[..pos]) {
            qck += v;
        }
    }
    (atk, spl, qck)
}

/// 從關鍵字前方往回解析最近一個百分比（支援 `+30%`、`+(85–100)%`、`(-10–-5)%`、`+50% 你施加的`）
fn parse_pct_before(before: &str) -> Option<f64> {
    let pct_idx = before.rfind('%')?;
    let tail = before[pct_idx + 1..].trim();
    // 僅允許空字串或已知修飾前綴（「你施加的」、「的」等），避免抓到前一個不相關數值
    if !tail.is_empty() && tail != "你施加的" && tail != "的" && tail != "額外" {
        return None;
    }
    let head = before[..pct_idx].trim_end();
    if let Some(no_paren) = head.strip_suffix(')') {
        let open = no_paren.rfind('(')?;
        let inner = &no_paren[open + 1..];
        let sign_prefix = if no_paren[..open].trim_end().ends_with('-') {
            -1.0
        } else {
            1.0
        };
        if let Some((a_s, b_s)) = split_range_dash(inner) {
            let a = a_s.trim().parse::<f64>().ok()?;
            let b = b_s.trim().parse::<f64>().ok()?;
            return Some(((a + b) * 0.5) * sign_prefix);
        }
        let v = inner.trim().parse::<f64>().ok()?;
        return Some(v * sign_prefix);
    }
    let mut start = head.len();
    for (idx, ch) in head.char_indices().rev() {
        if ch.is_ascii_digit() || ch == '.' || ch == '+' || ch == '-' {
            start = idx;
            if ch == '+' || ch == '-' {
                break;
            }
        } else {
            break;
        }
    }
    let num_str = head[start..].trim();
    if num_str.is_empty() || num_str == "+" || num_str == "-" {
        return None;
    }
    num_str.parse::<f64>().ok()
}

fn short_note(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() > 26 {
        format!("{}…", chars[..26].iter().collect::<String>())
    } else {
        s.to_string()
    }
}
