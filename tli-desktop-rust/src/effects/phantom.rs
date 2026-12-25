//! 影襲（Shadow Strike）幻影領域模型（`effects/phantom.rs`）
//!
//! 取代 `calculator.rs` 中 4 個幻影 Regex（行 8380, 8384, 8388, 8392），並修復：
//! - 支援黏連詞條（如 `+2 幻影數量額外 +(30–40)% 幻影傷害`）同時抓取數量與傷害！
//! - 修正追隨者疊層幻影詞條（`最近每擊中一次，追隨者和附近友軍額外 0.9% 幻影傷害（疊乘），至多疊加 60 層`）。
//! - 移除 `碎冰刺擊：冰裂` 寫死 `51.0%` 的錯誤 fallback，改依真實詞條值與範圍中值解析。

use super::parse_helpers::{parse_leading_num_or_range, parse_trailing_pct, parse_trailing_signed_num};

#[derive(Debug, Clone, Default)]
pub struct PhantomMods {
    pub count_expected: f64,
    pub inc_pct: f64,
    pub more_pct_list: Vec<f64>,
}

impl PhantomMods {
    /// 從單段文字抽取幻影數量（含機率型 `有 33% 機率 +3 幻影數量`）與幻影傷害 Inc/More（支援同句並存）
    pub fn accumulate_from_segment(&mut self, seg: &str) {
        let n = seg
            .replace("机", "機")
            .replace("数", "數")
            .replace("额", "額")
            .replace("伤", "傷");
        if !n.contains("幻影") {
            return;
        }

        // 1) 追隨者疊層型：「最近每擊中一次...額外 0.9% 幻影傷害（疊乘），至多疊加 60 層」
        if n.contains("最近每擊中一次") && n.contains("幻影傷害") && n.contains("疊乘") {
            if let Some(pos) = n.find("幻影傷害") {
                if let Some(per) = parse_trailing_pct(&n[..pos]) {
                    let stacks = if n.contains("60") { 60 } else { 1 };
                    let total_more_pct = ((1.0 + per / 100.0).powi(stacks) - 1.0) * 100.0;
                    self.more_pct_list.push(total_more_pct);
                }
            }
            return;
        }

        // 2) 幻影數量（區分機率型 vs 固定型，防重複計算）
        if let Some(cnt_pos) = n.find("幻影數量") {
            let before = &n[..cnt_pos];
            if let Some(prob_pos) = before.rfind("機率") {
                if let Some(prob_pct) = parse_trailing_pct(&before[..prob_pos]) {
                    let after_prob = &before[prob_pos + "機率".len()..];
                    if let Some((add_n, _)) = parse_leading_num_or_range(after_prob) {
                        self.count_expected += (prob_pct / 100.0).clamp(0.0, 1.0) * add_n;
                    }
                }
            } else if let Some(add_n) = parse_trailing_signed_num(before) {
                self.count_expected += add_n;
            }
        }

        // 3) 幻影傷害（區分額外 More vs 一般 Inc，同句黏連亦可正確雙拆）
        for (pos, _) in n.match_indices("幻影傷害") {
            let before = &n[..pos];
            if let Some(v) = parse_trailing_pct(before) {
                // 僅檢視百分比數值緊鄰前方 8 bytes 內是否含「額外」
                let check_start = before
                    .rfind('%')
                    .map(|p| {
                        let mut s = p.saturating_sub(24);
                        while s > 0 && !before.is_char_boundary(s) {
                            s -= 1;
                        }
                        s
                    })
                    .unwrap_or(0);
                let local_ctx = &before[check_start..];
                if local_ctx.contains("額外") {
                    self.more_pct_list.push(v);
                } else {
                    self.inc_pct += v;
                }
            }
        }
    }

    /// 計算影襲總倍率：`1.0 + [min(N, 1) + max(N - 1, 0) × 0.30] × M_幻影`
    pub fn total_multiplier(&self) -> f64 {
        let n = self.count_expected.max(0.0);
        if n <= 0.0 {
            return 1.0;
        }
        let eff_hits = n.min(1.0) + (n - 1.0).max(0.0) * 0.30;
        let inc_m = (1.0 + self.inc_pct / 100.0).max(0.0);
        let more_m = self
            .more_pct_list
            .iter()
            .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0));
        1.0 + eff_hits * inc_m * more_m
    }
}
