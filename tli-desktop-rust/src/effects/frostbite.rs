//! 冰結與冰封領域模型（`effects/frostbite.rs`）
//!
//! 取代 `calculator.rs` 中 `FROSTBITE_MAX_RE` 與 `FROSTBITE_EFF_RE`（行 6947, 6951），並修復：
//! - 補齊神格石板 `leg_knowledge_590`（`每有 1 層聚能祝福上限，+4 冰結值上限，最多疊加 18 層`）被行級 skip 誤殺。
//! - 補齊 `[第一片畸雪飄落時]`（每種異常/控制/詛咒狀態視為額外 50 點冰結值，上限 350）。
//! - 支援簡體字與 `(a–b)` 範圍數值。
//! - 依 Q4 決策：冰結冰冷承受傷害改採**獨立乘區疊乘**（不與膽怯等全域 `taken_pct` 同桶相加）。

use super::parse_helpers::{parse_leading_num_or_range, parse_trailing_pct, parse_trailing_signed_num};

#[derive(Debug, Clone, Default)]
pub struct FrostbiteEvaluation {
    pub cannot_frostbite: bool,
    pub max_bonus: f64,
    pub hard_cap: f64,
    pub effect_inc_pct: f64,
    pub effect_more_list: Vec<f64>,
    pub has_explicit_source: bool,
    pub has_first_snow_override: bool,
    pub extra_rating_from_statuses: f64,
}

impl FrostbiteEvaluation {
    pub fn evaluate(
        texts: &[String],
        focus_blessing_max: i32,
        active_enemy_status_count: usize,
        skill_has_cold: bool,
    ) -> (bool, f64, f64, f64, f64, bool) {
        let mut ev = Self {
            hard_cap: 120.0,
            ..Self::default()
        };

        for block in texts {
            let n = block
                .replace("结", "結")
                .replace("额外", "額外")
                .replace("上限", "上限");
            if n.contains("無法造成冰結") || n.contains("无法造成冰結") {
                ev.cannot_frostbite = true;
            }
            if n.contains("雪上加霜")
                || n.contains("冰結值可突破最大上限")
                || n.contains("冰結值可以突破最大上限")
            {
                if n.contains("200") {
                    ev.hard_cap = ev.hard_cap.max(200.0);
                } else if n.contains("150") {
                    ev.hard_cap = ev.hard_cap.max(150.0);
                } else {
                    ev.hard_cap = ev.hard_cap.max(200.0);
                }
            }
            if n.contains("第一片畸雪飄落時")
                || n.contains("敵人身上每種控制類狀態、異常狀態和詛咒都視為額外擁有 50 點冰結值")
            {
                ev.has_first_snow_override = true;
                ev.hard_cap = ev.hard_cap.max(350.0);
            }
            if n.contains("施加冰結")
                || n.contains("造成冰結")
                || n.contains("使敵人冰結")
                || n.contains("敵人被冰結")
                || n.contains("冰結機率")
                || n.contains("凍傷")
                || n.contains("凜冽冰凍")
                || n.contains("先知的悼言")
                || n.contains("冰結之心")
                || n.contains("對敵人附加冰結")
            {
                ev.has_explicit_source = true;
            }

            for raw_seg in n.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                // 特別處理 `leg_knowledge_590`：「每有 1 層聚能祝福上限，+4 冰結值上限，最多疊加 18 層」
                if seg.contains("聚能祝福上限") && seg.contains("冰結值上限") {
                    if let Some(val_pos) = seg.find("冰結值上限") {
                        if let Some(per) = parse_trailing_signed_num(&seg[..val_pos]) {
                            let layers = focus_blessing_max.clamp(0, 18) as f64;
                            ev.max_bonus += per * layers;
                        }
                    }
                    continue;
                }
                // 一般子句若含動態條件「每有/每造成」則略過該單一子句
                for sub_raw in seg.split(|c| c == '，' || c == ',') {
                    let sub = sub_raw.trim();
                    if sub.is_empty() || sub.contains("每有") || sub.contains("每造成") {
                        continue;
                    }
                    if let Some(pos) = sub.find("冰結值上限") {
                        if let Some(v) = parse_trailing_signed_num(&sub[..pos]) {
                            ev.max_bonus += v;
                        }
                    } else if let Some(pos) = sub.find("冰結值 上限") {
                        if let Some(v) = parse_trailing_signed_num(&sub[..pos]) {
                            ev.max_bonus += v;
                        }
                    }
                    if let Some(pos) = sub.find("冰結效果") {
                        if let Some(v) = parse_trailing_pct(&sub[..pos]) {
                            let is_more = sub[..pos].contains("額外");
                            if is_more {
                                ev.effect_more_list.push(v);
                            } else {
                                ev.effect_inc_pct += v;
                            }
                        }
                    }
                }
            }
        }

        // `[第一片畸雪飄落時]`：每種敵方異常/控制/詛咒視為額外 50 點冰結值（上限 350）
        if ev.has_first_snow_override && active_enemy_status_count > 0 {
            ev.extra_rating_from_statuses = (active_enemy_status_count as f64 * 50.0).min(350.0);
        }

        let frostbite_active = !ev.cannot_frostbite
            && (ev.has_explicit_source
                || (ev.max_bonus > 0.0 && skill_has_cold)
                || ev.extra_rating_from_statuses > 0.0);
        let rating = if frostbite_active {
            (10.0 + ev.max_bonus + ev.extra_rating_from_statuses).clamp(0.0, ev.hard_cap)
        } else {
            0.0
        };
        let more_mult = ev
            .effect_more_list
            .iter()
            .fold(1.0, |acc, m| acc * (1.0 + m / 100.0).max(0.0));
        let eff_mult = (1.0 + ev.effect_inc_pct / 100.0).max(0.0) * more_mult;
        let cold_taken_pct = if frostbite_active {
            rating * eff_mult
        } else {
            0.0
        };
        let eff_pct_display = (eff_mult - 1.0) * 100.0;
        let freeze_active = frostbite_active && rating >= 100.0;

        let _ = parse_leading_num_or_range;
        (
            frostbite_active,
            rating,
            ev.hard_cap,
            eff_pct_display,
            cold_taken_pct,
            freeze_active,
        )
    }
}
