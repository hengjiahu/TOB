//! 跨屬性連動（「同樣作用於」）與加劇領域模型（`effects/linkage.rs`）
//!
//! 取代 `calculator.rs` 中原本散落的 `GALE_RATIO_RE`、`AREA_TO_DMG_RE`、`MS_TO_STAT_RE`、
//! `LIFE_TO_ES_RE`、`MAGUS_ORIGIN_RE`、`AFF_EFF_RE`、`AFF_CAP_RE`、`RECENT_LIFE_PEN_RE`：
//! - 全部採純字串掃描（零 Regex），相容繁簡與範圍數值 `(a–b)`。
//! - 嚴格區分 `狂風`（投射物速度 Inc → 額外傷害 More，全域限 1，絕不吃 More 投射物速度）
//!   與 `盲眼之視`（投射物速度 Inc → 投射物傷害 Inc）。
//! - 支援 `技能範圍 → 範圍傷害`（Inc/More + 上限裁切）、`技能範圍 → 投射物速度`、
//!   `移動速度 → 冷卻/攻施速`、`督軍的悼言`、`過激進化論`、`最大生命% → 基礎護盾`、
//!   `耗血門檻 → 護甲減傷穿透`、以及 `加劇` 與 `[真實之焰]`。

use serde::{Deserialize, Serialize};

/// 跨屬性連動結果快照（於 Phase C3 / C4 結算）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkageEvaluation {
    /// `狂風` 比例（如 Some(60.0)），全域僅取最高 1 次，僅吃投射物速度 Inc
    pub gale_ratio_pct: Option<f64>,
    /// `盲眼之視`：投射物速度加成 → 投射物傷害 (Inc) 比例清單
    pub proj_speed_to_inc_ratios: Vec<(f64, String)>,
    /// `技能範圍 → 範圍傷害`（`(比例%, 是否More, 上限%, 原文)`）
    pub area_to_dmg_rules: Vec<(f64, bool, Option<f64>, String)>,
    /// `寒枝扭結`：`技能範圍 → 投射物速度`（`(比例%, 原文)`）
    pub area_to_proj_speed_rules: Vec<(f64, String)>,
    /// `移動速度 → 冷卻／攻施速`（`(比例%, 是否冷卻, 原文)`）
    pub move_speed_to_stat_rules: Vec<(f64, bool, String)>,
    /// `最大生命% → 基礎護盾`（`(比例%, 原文)`）
    pub life_to_es_pcts: Vec<(f64, String)>,
    /// `最近消耗 X% 以上最大生命 → +Y% 護甲減傷穿透`
    pub recent_life_pen_rules: Vec<(f64, f64, String)>,
    /// `督軍的悼言`：火焰抗性上限加減 100% 同步冰冷與閃電抗性上限
    pub warlord_dirge_res_cap_sync: bool,
    /// `過激進化論`：魔靈之源效果 40% 同步至光環效果
    pub overevolution_magus_to_aura: bool,
    /// `魔靈之源效果` 總加成（%）
    pub magus_origin_effect_pct: f64,
    /// `貫注效果` 總加成（%）
    pub focus_effect_pct: f64,
    /// 加劇狀態
    pub affliction: AfflictionState,
}

/// 加劇（Affliction）與 `[真實之焰]` 狀態
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AfflictionState {
    pub has_affliction: bool,
    pub has_true_flame: bool,
    pub effect_pct: f64,
    pub cap_bonus: f64,
    pub max_pct: f64,
}

impl LinkageEvaluation {
    /// 從全生效文字與神格石板核心節點 ID 一次性掃描所有跨屬性連動規則（零 Regex）
    pub fn scan(texts: &[String], has_core_gale_node: bool) -> Self {
        let mut ev = Self::default();
        if has_core_gale_node {
            ev.gale_ratio_pct = Some(60.0);
        }

        for block in texts {
            // 狂風標籤識別（含無比例字樣之標題）
            if has_gale_keyword(block) {
                ev.gale_ratio_pct = Some(ev.gale_ratio_pct.unwrap_or(60.0));
            }
            if block.contains("督軍的悼言")
                || block.contains("對火焰抗性上限增加或減少的 100% 同樣作用於冰冷和閃電抗性上限")
            {
                ev.warlord_dirge_res_cap_sync = true;
            }
            if block.contains("過激進化論")
                || block.contains("對魔靈之源效果最終加成的 40% 同樣作用於")
            {
                ev.overevolution_magus_to_aura = true;
            }
            if block.contains("真實之焰")
                || block.contains("加劇對其受到的持續傷害額外加成的 65%")
            {
                ev.affliction.has_true_flame = true;
                ev.affliction.has_affliction = true;
            }
            if block.contains("加劇") {
                ev.affliction.has_affliction = true;
            }

            for raw_seg in block.split(|c| c == '；' || c == ';' || c == '\n') {
                let seg = raw_seg.trim();
                if seg.is_empty() {
                    continue;
                }
                let norm = normalize_linkage_text(seg);

                // 1) 投射物速度連動（區分狂風 More vs 盲眼之視 Inc）
                if norm.contains("投射物速度") && norm.contains("同樣作用於") {
                    if let Some(ratio) = parse_ratio_before_apply(&norm, "投射物速度") {
                        if norm.contains("額外加成") {
                            ev.gale_ratio_pct = Some(
                                ev.gale_ratio_pct
                                    .map(|p| p.max(ratio))
                                    .unwrap_or(ratio),
                            );
                        } else if norm.contains("投射物傷害") {
                            ev.proj_speed_to_inc_ratios.push((ratio, seg.to_string()));
                        }
                    }
                }

                // 2) 技能範圍 → 範圍傷害 / 投射物速度
                if norm.contains("技能範圍") && norm.contains("同樣作用於") {
                    if norm.contains("範圍傷害") {
                        if let Some(ratio) = parse_ratio_before_apply(&norm, "技能範圍") {
                            let is_more = norm.contains("額外加成");
                            let cap = parse_max_cap_after(&norm);
                            ev.area_to_dmg_rules
                                .push((ratio, is_more, cap, seg.to_string()));
                        }
                    } else if norm.contains("投射物速度") {
                        if let Some(ratio) = parse_ratio_before_apply(&norm, "技能範圍") {
                            ev.area_to_proj_speed_rules.push((ratio, seg.to_string()));
                        }
                    }
                }

                // 3) 移動速度 → 位移冷卻 / 技能冷卻 / 攻施速
                if norm.contains("移動速度") && norm.contains("同樣作用於") {
                    if let Some(ratio) = parse_ratio_before_apply(&norm, "移動速度") {
                        if norm.contains("冷卻") {
                            ev.move_speed_to_stat_rules
                                .push((ratio, true, seg.to_string()));
                        } else if norm.contains("攻擊和施法速度")
                            || norm.contains("攻擊與施法速度")
                        {
                            ev.move_speed_to_stat_rules
                                .push((ratio, false, seg.to_string()));
                        }
                    }
                }

                // 4) 最大生命% → 基礎護盾
                if let Some(pct) = parse_life_to_es_pct(&norm) {
                    ev.life_to_es_pcts.push((pct, seg.to_string()));
                }

                // 5) 最近消耗 X% 以上最大生命 → +Y% 護甲減傷穿透
                if let Some((req_pct, pen_v)) = parse_recent_life_pen(&norm) {
                    ev.recent_life_pen_rules
                        .push((req_pct, pen_v, seg.to_string()));
                }

                // 6) 魔靈之源效果 & 貫注效果
                ev.magus_origin_effect_pct += scan_signed_pct_before(&norm, "魔靈之源效果");
                ev.focus_effect_pct += scan_signed_pct_before(&norm, "貫注效果");
                ev.focus_effect_pct += scan_signed_pct_before(&norm, "貫注的增益效果");

                // 7) 加劇效果 & 加劇上限
                let aff_eff = scan_signed_pct_before(&norm, "加劇效果");
                if aff_eff.abs() > 1e-9 {
                    ev.affliction.effect_pct += aff_eff;
                    ev.affliction.has_affliction = true;
                }
                let aff_cap = scan_signed_num_before_any(&norm, &["加劇值上限", "加劇上限"]);
                if aff_cap.abs() > 1e-9 {
                    ev.affliction.cap_bonus += aff_cap;
                    ev.affliction.has_affliction = true;
                }
            }
        }

        if ev.affliction.has_affliction {
            ev.affliction.max_pct = (100.0 + ev.affliction.cap_bonus).max(0.0)
                * (1.0 + ev.affliction.effect_pct / 100.0).max(0.0);
        }

        ev
    }
}

fn normalize_linkage_text(s: &str) -> String {
    s.replace("同样作用于", "同樣作用於")
        .replace("同样于", "同樣作用於")
        .replace("同樣於", "同樣作用於")
        .replace("范围", "範圍")
        .replace("伤害", "傷害")
        .replace("移动", "移動")
        .replace("额外", "額外")
        .replace("冷却", "冷卻")
        .replace("恢复", "恢復")
        .replace("回复", "回復")
        .replace("护盾", "護盾")
        .replace("护甲", "護甲")
        .replace("攻击", "攻擊")
        .replace("获得", "獲得")
        .replace("等同于", "等同於")
        .replace("对", "對")
        .replace("減少", "減少")
        .replace("减少", "減少")
}

fn has_gale_keyword(block: &str) -> bool {
    block.contains("【狂風】")
        || block.contains("[狂風]")
        || block.contains("狂風：")
        || block.contains("狂風:")
        || block.contains("狂風 —")
        || block.lines().any(|l| l.trim() == "狂風")
}

/// 擷取 `keyword` 與 `同樣作用於` 之間的百分比數值（支援 `(50–70)%` 範圍）
fn parse_ratio_before_apply(norm: &str, keyword: &str) -> Option<f64> {
    let apply_pos = norm.find("同樣作用於")?;
    let before_apply = &norm[..apply_pos];
    let kw_pos = before_apply.rfind(keyword)?;
    let between = &before_apply[kw_pos + keyword.len()..];
    parse_first_pct_or_range(between)
}

fn parse_max_cap_after(norm: &str) -> Option<f64> {
    let apply_pos = norm.find("同樣作用於")?;
    let after = &norm[apply_pos..];
    for marker in ["最多", "上限", "至多"] {
        if let Some(pos) = after.find(marker) {
            let tail = &after[pos + marker.len()..];
            if let Some(v) = parse_first_pct_or_range(tail) {
                return Some(v);
            }
        }
    }
    None
}

fn parse_first_pct_or_range(s: &str) -> Option<f64> {
    let pct_idx = s.find('%')?;
    let head = s[..pct_idx].trim_end();
    if let Some(no_paren) = head.strip_suffix(')') {
        let open = no_paren.rfind('(')?;
        let inner = &no_paren[open + 1..];
        for sep in ['–', '~', '—'] {
            if let Some(pos) = inner.find(sep) {
                let a = inner[..pos].trim().parse::<f64>().ok()?;
                let b = inner[pos + sep.len_utf8()..].trim().parse::<f64>().ok()?;
                return Some((a + b) * 0.5);
            }
        }
        if inner.len() > 1 {
            if let Some(pos) = inner[1..].find('-') {
                let a = inner[..pos + 1].trim().parse::<f64>().ok()?;
                let b = inner[pos + 2..].trim().parse::<f64>().ok()?;
                return Some((a + b) * 0.5);
            }
        }
        return inner.trim().parse::<f64>().ok();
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
    head[start..].trim().parse::<f64>().ok()
}

fn parse_life_to_es_pct(norm: &str) -> Option<f64> {
    if !(norm.contains("附加") || norm.contains("獲得")) {
        return None;
    }
    if !norm.contains("最大生命") || !norm.contains("護盾") {
        return None;
    }
    // 排除「每有 N 最大生命，…」這類動態縮放詞條
    if norm.contains('每') {
        return None;
    }
    // 優先抓 `最大生命 X%` 或 `X% 最大生命`
    if let Some(pos) = norm.find("最大生命") {
        let after = &norm[pos + "最大生命".len()..];
        if let Some(v) = parse_first_pct_or_range(after.split('的').next().unwrap_or(after)) {
            return Some(v);
        }
        let before = &norm[..pos];
        if let Some(v) = parse_trailing_pct(before) {
            return Some(v);
        }
    }
    None
}

fn parse_recent_life_pen(norm: &str) -> Option<(f64, f64)> {
    if !norm.contains("如果最近消耗了") || !norm.contains("護甲減傷穿透") {
        return None;
    }
    let after_spent = &norm[norm.find("如果最近消耗了")? + "如果最近消耗了".len()..];
    let req_pct = parse_first_pct_or_range(after_spent)?;
    let pen_pos = norm.find("護甲減傷穿透")?;
    let pen_v = parse_trailing_pct(&norm[..pen_pos])?;
    Some((req_pct, pen_v))
}

fn scan_signed_pct_before(norm: &str, keyword: &str) -> f64 {
    let compact: String = norm.chars().filter(|c| !c.is_whitespace()).collect();
    let mut sum = 0.0;
    for (pos, _) in compact.match_indices(keyword) {
        if let Some(v) = parse_trailing_pct(&compact[..pos]) {
            sum += v;
        }
    }
    sum
}

fn scan_signed_num_before_any(norm: &str, keywords: &[&str]) -> f64 {
    let compact: String = norm.chars().filter(|c| !c.is_whitespace()).collect();
    let mut sum = 0.0;
    for kw in keywords {
        for (pos, _) in compact.match_indices(kw) {
            if let Some(v) = parse_trailing_signed_num(&compact[..pos]) {
                sum += v;
            }
        }
    }
    sum
}

fn parse_trailing_pct(before: &str) -> Option<f64> {
    let trimmed = before.trim_end();
    let no_pct = trimmed.strip_suffix('%')?;
    parse_trailing_signed_num(no_pct)
}

fn parse_trailing_signed_num(before: &str) -> Option<f64> {
    let trimmed = before.trim_end();
    if let Some(no_paren) = trimmed.strip_suffix(')') {
        let open = no_paren.rfind('(')?;
        let inner = &no_paren[open + 1..];
        let sign = if no_paren[..open].trim_end().ends_with('-') {
            -1.0
        } else {
            1.0
        };
        for sep in ['–', '~', '—'] {
            if let Some(pos) = inner.find(sep) {
                let a = inner[..pos].trim().parse::<f64>().ok()?;
                let b = inner[pos + sep.len_utf8()..].trim().parse::<f64>().ok()?;
                return Some(((a + b) * 0.5) * sign);
            }
        }
        return inner.trim().parse::<f64>().ok().map(|v| v * sign);
    }
    let mut start = trimmed.len();
    for (idx, ch) in trimmed.char_indices().rev() {
        if ch.is_ascii_digit() || ch == '.' || ch == '+' || ch == '-' {
            start = idx;
            if ch == '+' || ch == '-' {
                break;
            }
        } else {
            break;
        }
    }
    let s = trimmed[start..].trim();
    if s.is_empty() || s == "+" || s == "-" {
        return None;
    }
    s.parse::<f64>().ok()
}
