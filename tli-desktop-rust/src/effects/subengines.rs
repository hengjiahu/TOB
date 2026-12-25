//! DoT／收割與召喚物／哨衛獨立子引擎（`effects/subengines.rs`）
//!
//! 取代 `calculator.rs` 中 7 個 Regex（行 8512, 8516, 8520, 8577, 8581, 8585, 8589），並徹底修復 Phase 4 審計抓出的致命 Bug：
//! 1. **根除雙算**：舊版 `DOT_INC_RE` 與 `MINION_INC_RE` 允許 `\s` 開頭，導致 `"額外 +25% 持續傷害"` /
//!    `"額外 +25% 哨衛傷害"` 同時進入 Inc 與 More（變成 `×1.5625`！）。本模組單次分類、嚴格互斥！
//! 2. **修復收割漏抓**：舊版 `REAP_SEC_RE` 強求「的」字，漏光全部 TLIDB `收割 0.3 秒持續傷害` 原文；
//!    現同時相容有無「的」字、範圍 `(1.3–1.5)` 與異常名稱（創傷／凋零／點燃）。
//! 3. **補齊真實 DoT 詞綴**：`惡化傷害`、正確字序 `火焰/腐蝕/物理/冰冷/閃電持續傷害`。
//! 4. **修復召喚物詞綴**：相容 `召喚物攻擊與施法速度`（與/和）、`哨衛技能釋放頻率`（區分 Inc/More）、
//!    `魔靈最大數量上限`。
//! 5. **Q4 標籤閘門**：非 DoT 主技能絕不輸出假 `estimated_dot_dps`；非召喚/哨衛主技能絕不輸出假
//!    `estimated_minion_dps`；且 `苦痛糾纏` 與 `加劇` 獨立疊乘！

use super::parse_helpers::{parse_leading_num_or_range, parse_trailing_pct, parse_trailing_signed_num};

#[derive(Debug, Clone, Default)]
pub struct DotSubEngineResult {
    pub has_dot_skill: bool,
    pub base_hit_sum: f64,
    pub inc_pct: f64,
    pub more_list: Vec<f64>,
    pub affliction_max_pct: f64,
    pub dot_curse_taken_pct: f64,
    pub reap_sec: f64,
    pub reap_recovery_pct: f64,
    pub estimated_dps: f64,
}

impl DotSubEngineResult {
    pub fn evaluate(
        texts: &[String],
        tags_display: &str,
        pre_global_hit_sum: f64,
        affliction_max_pct: f64,
        dot_curse_taken_pct: f64,
        reap_recovery_pct: f64,
    ) -> Self {
        // Q4：僅在主技能具備持續/異常/腐蝕/點燃/凋零/創傷/收割標籤時輸出 DoT 子引擎估算
        let has_dot_skill = tags_display.contains("持續")
            || tags_display.contains("異常")
            || tags_display.contains("腐蝕")
            || tags_display.contains("點燃")
            || tags_display.contains("凋零")
            || tags_display.contains("創傷")
            || tags_display.contains("收割")
            || tags_display.contains("惡化");

        if !has_dot_skill || pre_global_hit_sum <= 0.0 {
            return Self {
                has_dot_skill,
                ..Self::default()
            };
        }

        let mut inc_pct = 0.0_f64;
        let mut more_list: Vec<f64> = Vec::new();
        let mut reap_sec = 0.0_f64;

        const DOT_DMG_KEYWORDS: &[&str] = &[
            "火焰持續傷害",
            "冰冷持續傷害",
            "閃電持續傷害",
            "腐蝕持續傷害",
            "物理持續傷害",
            "持續火焰傷害",
            "持續腐蝕傷害",
            "持續物理傷害",
            "持續傷害",
            "點燃傷害",
            "創傷傷害",
            "凋零傷害",
            "異常傷害",
            "惡化傷害",
        ];

        for block in texts {
            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let n = seg.replace("额外", "額外").replace("伤害", "傷害");

                // 排除主體為敵人承受或召喚物的持續傷害詞條
                if n.contains("召喚物") || n.contains("受到的") || n.contains("敵人") {
                    continue;
                }

                // 收割 X 秒(的)持續/點燃/創傷/凋零傷害（修復漏「的」字 Bug）
                if let Some(rp) = n.find("收割") {
                    let after = &n[rp + "收割".len()..];
                    if let Some((sec, rest)) = parse_leading_num_or_range(after) {
                        let r = rest.trim_start();
                        if r.starts_with("秒")
                            && (r.contains("持續傷害")
                                || r.contains("點燃")
                                || r.contains("創傷")
                                || r.contains("凋零"))
                        {
                            reap_sec = reap_sec.max(sec);
                        }
                    }
                }

                // 單次互斥掃描：嚴格區分「額外 (More)」與一般「增加 (Inc)」，徹底根除雙算！
                if let Some(kw) = DOT_DMG_KEYWORDS.iter().find(|k| n.contains(**k)) {
                    if let Some(pos) = n.find(kw) {
                        let before = &n[..pos];
                        if let Some(v) = parse_trailing_pct(before) {
                            let is_more = before.contains("額外");
                            if is_more {
                                more_list.push(v);
                            } else {
                                inc_pct += v;
                            }
                        }
                    }
                }
            }
        }

        let inc_mult = (1.0 + inc_pct / 100.0).max(0.0);
        let more_mult = more_list
            .iter()
            .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0));
        // Q4：加劇與苦痛糾纏各自為獨立乘區疊乘
        let affliction_mult = (1.0 + affliction_max_pct / 100.0).max(0.0);
        let curse_mult = (1.0 + dot_curse_taken_pct / 100.0).max(0.0);
        let reap_mult = if reap_sec > 0.0 {
            1.0 + reap_sec * (1.0 + reap_recovery_pct / 100.0).max(0.1) * 0.25
        } else if reap_recovery_pct > 0.0 {
            1.0 + (reap_recovery_pct / 100.0) * 0.30
        } else {
            1.0
        };

        let estimated_dps =
            pre_global_hit_sum * inc_mult * more_mult * affliction_mult * curse_mult * reap_mult;

        Self {
            has_dot_skill,
            base_hit_sum: pre_global_hit_sum,
            inc_pct,
            more_list,
            affliction_max_pct,
            dot_curse_taken_pct,
            reap_sec,
            reap_recovery_pct,
            estimated_dps,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MinionSubEngineResult {
    pub has_minion_skill: bool,
    pub is_sentry: bool,
    pub base_avg_hit: f64,
    pub inc_pct: f64,
    pub more_list: Vec<f64>,
    pub speed_inc_pct: f64,
    pub speed_more_list: Vec<f64>,
    pub effective_freq: f64,
    pub base_count: i32,
    pub count_bonus: i32,
    pub total_count: i32,
    pub has_same_freq_resonance: bool,
    pub estimated_dps: f64,
}

impl MinionSubEngineResult {
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        texts: &[String],
        tags_display: &str,
        skill_is_spell: bool,
        avg_hit: f64,
        base_speed: f64,
        player_total_speed_inc_pct: f64,
        player_speed_more_factor: f64,
    ) -> Self {
        let is_sentry = tags_display.contains("哨衛");
        // Q4：僅在主技能具備召喚/哨衛/魔靈/智械標籤時輸出召喚子引擎估算（不再因未定宿命預設詞條誤觸發）
        let has_minion_skill = is_sentry
            || tags_display.contains("召喚")
            || tags_display.contains("魔靈")
            || tags_display.contains("智械");

        if !has_minion_skill || avg_hit <= 0.0 {
            return Self {
                has_minion_skill,
                is_sentry,
                ..Self::default()
            };
        }

        let mut inc_pct = 0.0_f64;
        let mut more_list: Vec<f64> = Vec::new();
        let mut speed_inc_pct = 0.0_f64;
        let mut speed_more_list: Vec<f64> = Vec::new();
        let mut count_bonus = 0_i32;
        let mut has_same_freq = false;

        const MINION_DMG_KEYWORDS: &[&str] = &[
            "召喚物傷害",
            "哨衛傷害",
            "魔靈傷害",
            "智械傷害",
            "召喚物法術傷害",
            "召喚物近戰傷害",
            "召喚物元素傷害",
            "召喚物火焰傷害",
            "召喚物冰冷傷害",
            "召喚物閃電傷害",
            "召喚物物理傷害",
            "召喚物腐蝕傷害",
        ];
        const MINION_SPD_KEYWORDS: &[&str] = &[
            "召喚物攻擊與施法速度",
            "召喚物攻擊和施法速度",
            "召喚物攻擊速度",
            "召喚物施法速度",
            "哨衛攻擊與施法速度",
            "哨衛攻擊和施法速度",
            "哨衛技能釋放頻率",
            "哨衛施法頻率",
            "哨衛攻擊速度",
        ];
        const MINION_CNT_KEYWORDS: &[&str] = &[
            "魔靈最大數量上限",
            "召喚物最大數量上限",
            "哨衛最大數量上限",
            "智械最大數量上限",
            "召喚物數量上限",
            "哨衛數量上限",
            "魔靈數量上限",
            "智械數量上限",
        ];

        for block in texts {
            if block.contains("同頻共振")
                || (skill_is_spell && block.contains("法術哨衛的釋放頻率"))
                || (!skill_is_spell && block.contains("攻擊哨衛的釋放頻率"))
            {
                has_same_freq = true;
            }
            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n' || c == '，' || c == ',') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let n = seg.replace("额外", "額外").replace("伤害", "傷害");

                // 傷害（單次互斥，根除「額外 +X% 哨衛傷害」雙算）
                if let Some(kw) = MINION_DMG_KEYWORDS.iter().find(|k| n.contains(**k)) {
                    if let Some(pos) = n.find(kw) {
                        let before = &n[..pos];
                        if let Some(v) = parse_trailing_pct(before) {
                            if before.contains("額外") {
                                more_list.push(v);
                            } else {
                                inc_pct += v;
                            }
                        }
                    }
                }

                // 速度（區分 Inc vs More，並補齊「與」與「哨衛技能釋放頻率」）
                if let Some(kw) = MINION_SPD_KEYWORDS.iter().find(|k| n.contains(**k)) {
                    if let Some(pos) = n.find(kw) {
                        let before = &n[..pos];
                        if let Some(v) = parse_trailing_pct(before) {
                            if before.contains("額外") {
                                speed_more_list.push(v);
                            } else {
                                speed_inc_pct += v;
                            }
                        }
                    }
                }

                // 數量上限（補齊 `魔靈最大數量上限`）
                if let Some(kw) = MINION_CNT_KEYWORDS.iter().find(|k| n.contains(**k)) {
                    if let Some(pos) = n.find(kw) {
                        if let Some(v) = parse_trailing_signed_num(&n[..pos]) {
                            count_bonus += v.round() as i32;
                        }
                    }
                }
            }
        }

        let base_count = if is_sentry { 2 } else { 3 };
        let total_count_i = (base_count + count_bonus).max(1);
        let total_count = total_count_i as f64;
        let inc_m = (1.0 + inc_pct / 100.0).max(0.0);
        let more_m = more_list
            .iter()
            .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0));
        let spd_more_m = speed_more_list
            .iter()
            .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0));
        let m_freq = if has_same_freq && is_sentry {
            base_speed
                * (1.0 + (player_total_speed_inc_pct + speed_inc_pct) / 100.0).max(0.1)
                * player_speed_more_factor
                * spd_more_m
        } else {
            base_speed * (1.0 + speed_inc_pct / 100.0).max(0.1) * spd_more_m
        };

        let estimated_dps = avg_hit * inc_m * more_m * m_freq * total_count;

        Self {
            has_minion_skill,
            is_sentry,
            base_avg_hit: avg_hit,
            inc_pct,
            more_list,
            speed_inc_pct,
            speed_more_list,
            effective_freq: m_freq,
            base_count,
            count_bonus,
            total_count: total_count_i,
            has_same_freq_resonance: has_same_freq,
            estimated_dps,
        }
    }
}
